//! Zip containers: Office and OpenDocument documents, and archives.
//!
//! A `.docx` is a zip whose `word/document.xml` is prose in XML; an `.xlsx` is
//! a zip whose `xl/sharedStrings.xml` holds the cells' text; an archive is a
//! zip of whatever was put in it, which may include another zip. All three are
//! the same walk: read the members with `zip`, translate each member as the
//! file its name says it is, and write the archive back.
//!
//! Members that are not text are put back byte for byte, which is what keeps
//! images, fonts and embedded objects intact. A member that is itself a zip
//! is translated in turn, up to [`DEPTH`] levels, so a document inside an
//! archive inside an archive is still reached.

use std::io::{Cursor, Read as _, Write as _};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::Error;
use crate::format::{Shape, shape};
use crate::text::translate_text;
use crate::walk::Walk;

/// How many containers deep the walk goes. A zip inside a zip inside a zip is
/// unusual and an archive that nests without end is not something a
/// translation should chase.
pub const DEPTH: usize = 16;

/// `bytes`, a ZIP archive, with the prose in every member translated.
///
/// The archive keeps its members, their names, their order and their
/// timestamps; a member's bytes change only where its own prose did.
pub struct ZipTranslation {
    /// Repacked archive bytes (or the original bytes if no member changed).
    pub bytes: Vec<u8>,
    /// Number of members whose uncompressed content changed.
    pub translated_members: usize,
    /// Number of members where prose was detected, whether or not the word
    /// table could change it.
    pub prose_members: usize,
    /// Number of prose members left unchanged because detection or the word
    /// table could not provide a translation.
    pub untranslated_members: usize,
}

#[derive(Debug, Default, Clone, Copy)]
struct MemberStats {
    prose: usize,
    translated: usize,
    untranslated: usize,
}

/// `bytes`, a ZIP archive, with the prose in its members translated.
///
/// Archive metadata such as comments, compression methods, permissions and
/// symbolic links is retained. The count is the number of members whose
/// textual bytes actually changed, not the archive's changed compressed
/// representation.
pub fn translate_zip(bytes: &[u8], walk: &mut Walk<'_>) -> Result<ZipTranslation, Error> {
    translate_zip_at(bytes, walk, 0)
}

fn translate_zip_at(
    bytes: &[u8],
    walk: &mut Walk<'_>,
    depth: usize,
) -> Result<ZipTranslation, Error> {
    if depth > DEPTH {
        return Err(Error::container("archive", "nested too deeply to read"));
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes.to_vec()))
        .map_err(|error| Error::container("archive", error))?;
    let comment = archive.comment().to_vec();
    let mut writer = ZipWriter::new(Cursor::new(Vec::with_capacity(bytes.len())));
    writer.set_raw_comment(comment.into_boxed_slice());
    let mut translated_members = 0;
    let mut prose_members = 0;
    let mut untranslated_members = 0;
    let mut unrepresentable_symlink = None;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| Error::container("archive", error))?;
        let name = entry.name().to_string();
        let mode = entry.unix_mode();
        let symlink = mode.is_some_and(|mode| mode & 0o170000 == 0o120000);
        let options: SimpleFileOptions = SimpleFileOptions::default()
            .compression_method(entry.compression())
            .last_modified_time(entry.last_modified().unwrap_or_default())
            .unix_permissions(mode.unwrap_or(if entry.is_dir() { 0o755 } else { 0o644 }));
        if entry.is_dir() {
            writer
                .add_directory(name, options)
                .map_err(|error| Error::container("archive", error))?;
            continue;
        }
        let member = read_member(&mut entry, &name)?;
        if symlink {
            match String::from_utf8(member) {
                Ok(target) => writer
                    .add_symlink(name, target, options)
                    .map_err(|error| Error::container("archive", error))?,
                Err(_) => unrepresentable_symlink = Some(name),
            }
            continue;
        }
        let (translated, stats) = translate_member(&name, &member, walk, depth)?;
        prose_members += stats.prose;
        translated_members += stats.translated;
        untranslated_members += stats.untranslated;
        writer
            .start_file(name, options)
            .map_err(|error| Error::container("archive", error))?;
        writer
            .write_all(&translated)
            .map_err(|error| Error::container("archive", error))?;
    }
    if translated_members == 0 {
        return Ok(ZipTranslation {
            bytes: bytes.to_vec(),
            translated_members,
            prose_members,
            untranslated_members,
        });
    }
    if let Some(name) = unrepresentable_symlink {
        return Err(Error::container(
            &name,
            "cannot preserve a symlink target that is not valid UTF-8 while repacking the archive",
        ));
    }
    let cursor = writer
        .finish()
        .map_err(|error| Error::container("archive", error))?;
    Ok(ZipTranslation {
        bytes: cursor.into_inner(),
        translated_members,
        prose_members,
        untranslated_members,
    })
}

fn read_member(entry: &mut zip::read::ZipFile<'_>, name: &str) -> Result<Vec<u8>, Error> {
    // The size in an untrusted ZIP header is attacker-controlled; do not
    // reserve from it before we have read and validated the member.
    let mut member = Vec::new();
    entry
        .read_to_end(&mut member)
        .map_err(|error| Error::container(name, error))?;
    Ok(member)
}

/// One member's bytes, translated as what its name says it is.
fn translate_member(
    name: &str,
    bytes: &[u8],
    walk: &mut Walk<'_>,
    depth: usize,
) -> Result<(Vec<u8>, MemberStats), Error> {
    match shape(name, bytes) {
        Shape::Binary | Shape::Unsupported(_) | Shape::OtherContainer => {
            Ok((bytes.to_vec(), MemberStats::default()))
        }
        Shape::Container => {
            let nested = translate_zip_at(bytes, walk, depth + 1)?;
            let stats = MemberStats {
                prose: nested.prose_members,
                translated: nested.translated_members,
                untranslated: nested.untranslated_members,
            };
            Ok((nested.bytes, stats))
        }
        Shape::Text(format) => {
            let Ok(text) = std::str::from_utf8(bytes) else {
                return Ok((bytes.to_vec(), MemberStats::default()));
            };
            let output = translate_text(text, format, walk)?;
            let stats = if output.label.is_empty() {
                MemberStats::default()
            } else if output.rewritten == 0 {
                MemberStats {
                    prose: 1,
                    translated: 0,
                    untranslated: 1,
                }
            } else {
                MemberStats {
                    prose: 1,
                    translated: 1,
                    untranslated: 0,
                }
            };
            Ok((output.text.into_bytes(), stats))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write as _};

    use zip::write::SimpleFileOptions;
    use zip::{ZipArchive, ZipWriter};

    use super::read_member;

    #[test]
    fn declared_zip_size_does_not_drive_member_buffer_capacity() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(
                "notes.txt",
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
            )
            .expect("the text member");
        writer
            .write_all(b"The actual member is small.")
            .expect("the member content");
        let mut bytes = writer.finish().expect("the archive").into_inner();

        let local = bytes
            .windows(4)
            .position(|window| window == b"PK\x03\x04")
            .expect("local file header");
        bytes[local + 22..local + 26].copy_from_slice(&u32::MAX.to_le_bytes());
        let central = bytes
            .windows(4)
            .position(|window| window == b"PK\x01\x02")
            .expect("central directory entry");
        bytes[central + 24..central + 28].copy_from_slice(&u32::MAX.to_le_bytes());

        let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("the mutated archive");
        let mut entry = archive.by_index(0).expect("the member");
        let member = read_member(&mut entry, "notes.txt").expect("the data is readable");

        assert_eq!(member, b"The actual member is small.");
        assert!(
            member.capacity() < 1024 * 1024,
            "member capacity must follow the actual data, not the declared size"
        );
    }
}
