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
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::Error;
use crate::format::{Shape, shape};
use crate::text::translate_text;
use crate::walk::Walk;

/// How many containers deep the walk goes. A zip inside a zip inside a zip is
/// unusual and an archive that nests without end is not something a
/// translation should chase.
pub const DEPTH: usize = 16;

/// `bytes`, a zip archive, with the prose in every member translated.
///
/// The archive keeps its members, their names, their order and their
/// timestamps; a member's bytes change only where its own prose did.
pub fn translate_zip(bytes: &[u8], walk: &mut Walk<'_>) -> Result<Vec<u8>, Error> {
    translate_zip_at(bytes, walk, 0)
}

fn translate_zip_at(bytes: &[u8], walk: &mut Walk<'_>, depth: usize) -> Result<Vec<u8>, Error> {
    if depth > DEPTH {
        return Err(Error::container("archive", "nested too deeply to read"));
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes.to_vec()))
        .map_err(|error| Error::container("archive", error))?;
    let mut writer = ZipWriter::new(Cursor::new(Vec::with_capacity(bytes.len())));
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| Error::container("archive", error))?;
        let name = entry.name().to_string();
        let options: SimpleFileOptions = SimpleFileOptions::default()
            .compression_method(if entry.is_dir() {
                CompressionMethod::Stored
            } else {
                CompressionMethod::Deflated
            })
            .last_modified_time(entry.last_modified().unwrap_or_default())
            .unix_permissions(entry.unix_mode().unwrap_or(0o644));
        if entry.is_dir() {
            writer
                .add_directory(name, options)
                .map_err(|error| Error::container("archive", error))?;
            continue;
        }
        let mut member = Vec::with_capacity(usize::try_from(entry.size()).unwrap_or(0));
        entry
            .read_to_end(&mut member)
            .map_err(|error| Error::container(&name, error))?;
        let translated = translate_member(&name, &member, walk, depth)?;
        writer
            .start_file(name, options)
            .map_err(|error| Error::container("archive", error))?;
        writer
            .write_all(&translated)
            .map_err(|error| Error::container("archive", error))?;
    }
    let cursor = writer
        .finish()
        .map_err(|error| Error::container("archive", error))?;
    Ok(cursor.into_inner())
}

/// One member's bytes, translated as what its name says it is.
fn translate_member(
    name: &str,
    bytes: &[u8],
    walk: &mut Walk<'_>,
    depth: usize,
) -> Result<Vec<u8>, Error> {
    match shape(name, bytes) {
        Shape::Binary | Shape::Unsupported(_) => Ok(bytes.to_vec()),
        Shape::Container => translate_zip_at(bytes, walk, depth + 1),
        Shape::Text(format) => {
            let Ok(text) = std::str::from_utf8(bytes) else {
                return Ok(bytes.to_vec());
            };
            Ok(translate_text(text, format, walk).text.into_bytes())
        }
    }
}
