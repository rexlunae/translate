//! What a file is, as far as the walk is concerned.
//!
//! A file is one of three things. It may be **binary** — not text in any
//! encoding uast's readers decode — and then it is carried through untouched,
//! because there is no prose in it to translate and rebuilding it would only
//! risk the bytes. It may be **text that uast reads into a tree** — Rust and
//! YAML through the tree-sitter bridge with the contents reader, JSON and XML
//! through their own readers, everything else as discourse — and then the
//! walk rewrites its prose leaves. Or it may be a **zip container**, an Office
//! document or an archive, whose members are each one of the above.
//!
//! Which reader a text gets is decided by [`FileFormat`], uast's own registry
//! of extensions, signatures and families, so a format uast learns is a
//! format this crate handles.

use uast_grammar::FileFormat;

/// What kind of file the bytes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// The bytes are not text: copy them through.
    Binary,
    /// The bytes are text that uast reads with one of its readers.
    Text(Format),
    /// The bytes are a zip container whose members are files of their own.
    Container,
    /// The format is a container, but it is not a ZIP archive this crate can
    /// walk. Its bytes can still be copied through without loss.
    OtherContainer,
    /// The bytes are a container of a format no uast reader reads. Nothing is
    /// copied or destroyed; the answer says *why* there is nothing to
    /// translate, which "binary" cannot.
    Unsupported(Unsupported),
}

/// A container format this crate recognises and does not read.
///
/// Recognition is by signature, never by extension, so a file named `.doc`
/// that is really a zip is read as what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsupported {
    /// A Compound File Binary — the container under Word 97-2003 (`d0cf11e0`),
    /// Excel 97-2003, PowerPoint 97-2003 and OLE documents. uast has no reader
    /// for it; <https://github.com/rexlunae/uast/issues/384>.
    CompoundFile,
    /// A Word 6/95 document (`0d 44 4f 43`), the older OLE container that a
    /// Word 97-2003 reader would not accept. Also unread.
    OleDocument,
}

impl Unsupported {
    /// What to call the format in a sentence.
    pub const fn name(self) -> &'static str {
        match self {
            Self::CompoundFile => "legacy Office (Compound File Binary)",
            Self::OleDocument => "legacy Office (OLE document)",
        }
    }
}

/// The signatures of the containers nobody reads, longest first so a shorter
/// one never shadows a longer one.
const UNSUPPORTED: &[(&[u8], Unsupported)] = &[
    (
        &[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1],
        Unsupported::CompoundFile,
    ),
    (&[0x0d, 0x44, 0x4f, 0x43], Unsupported::OleDocument),
];

/// The text reader a file's own format calls for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Read by the tree-sitter bridge, which finds the prose inside comments,
    /// docstrings and string literals.
    Source(Source),
    /// Plain text: the whole file is prose.
    Text,
    /// Markup and data whose prose is in text nodes and attribute values.
    Markup(Markup),
}

/// A language the tree-sitter bridge reads into a spine tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Rust, as `.rs`.
    Rust,
    /// YAML, as `.yaml`.
    Yaml,
}

/// A markup language whose text is prose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Markup {
    /// XML, and the document formats built on it (SVG, Word document parts).
    Xml,
    /// JSON and the data files built on it.
    Json,
}

/// What `name` and `bytes` are.
///
/// The order is what matters, and it was wrong once: a container is looked for
/// **before** the file is called binary, because a container's header may be
/// mostly zeros (a Compound File's is) and its members may be text even though
/// its own bytes are not.
pub fn shape(name: &str, bytes: &[u8]) -> Shape {
    if let Some(unsupported) = unsupported(bytes) {
        return Shape::Unsupported(unsupported);
    }
    if is_zip(bytes) || is_zip_extension(name) {
        return Shape::Container;
    }
    let format = FileFormat::of_path(name).or_else(|| FileFormat::of_magic(bytes));
    let container = format.as_ref().is_some_and(FileFormat::is_container);
    if container {
        return if is_zip(bytes) || is_zip_extension(name) {
            Shape::Container
        } else {
            Shape::OtherContainer
        };
    }
    if is_binary(bytes) || is_binary_name(name) {
        return Shape::Binary;
    }
    Shape::Text(text_format(name, format))
}

/// The container signature at the start of `bytes`, when it is one nobody
/// reads.
fn unsupported(bytes: &[u8]) -> Option<Unsupported> {
    UNSUPPORTED
        .iter()
        .find(|(signature, _)| bytes.starts_with(signature))
        .map(|(_, unsupported)| *unsupported)
}

/// Whether `bytes` opens like a zip: a local file header, an end-of-central-
/// directory record (an empty archive), or a spanning marker.
pub fn is_zip(bytes: &[u8]) -> bool {
    [&b"PK\x03\x04"[..], &b"PK\x05\x06"[..], &b"PK\x07\x08"[..]]
        .iter()
        .any(|signature| bytes.starts_with(signature))
}

/// Package formats whose container is ZIP, even if their extension is more
/// specific than `.zip`.
fn is_zip_extension(name: &str) -> bool {
    has_extension(
        name,
        &[
            "zip", "docx", "xlsx", "pptx", "odt", "ods", "odp", "epub", "jar", "war", "3mf",
        ],
    )
}

/// The reader for `name`, given what uast's registry says its format is.
fn text_format(name: &str, format: Option<FileFormat>) -> Format {
    if matches!(format, Some(FileFormat::Json)) || has_extension(name, &["json", "jsonc", "ipynb"])
    {
        return Format::Markup(Markup::Json);
    }
    if matches!(format, Some(FileFormat::Xml | FileFormat::Svg))
        || has_extension(name, &["xml", "svg", "plist", "xsd", "xhtml"])
    {
        return Format::Markup(Markup::Xml);
    }
    if has_extension(name, &["rs"]) {
        return Format::Source(Source::Rust);
    }
    if matches!(format, Some(FileFormat::Yaml)) || has_extension(name, &["yml", "yaml"]) {
        return Format::Source(Source::Yaml);
    }
    Format::Text
}

fn has_extension(name: &str, extensions: &[&str]) -> bool {
    std::path::Path::new(name)
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|extension| {
            extensions
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

/// Whether the bytes are not text this crate will read.
///
/// A NUL byte in the first few kilobytes is the oldest and most reliable sign
/// that a file is not meant to be read as text, and invalid UTF-8 settles it.
/// Neither means much for a **container**: a Compound File's header is mostly
/// zeros and a zip's is not text, while the members inside them may be prose.
/// So a container is not binary, whatever its own header looks like; its
/// members are asked one at a time.
pub fn is_binary(bytes: &[u8]) -> bool {
    if unsupported(bytes).is_some() || is_zip(bytes) {
        return false;
    }
    let head = &bytes[..bytes.len().min(8192)];
    if head.contains(&0) {
        return true;
    }
    match std::str::from_utf8(head) {
        Ok(_) => false,
        // A multi-byte sequence cut by the end of what was inspected is not
        // an error about the file.
        Err(error) => error.error_len().is_some() || head.len() == bytes.len(),
    }
}

/// Whether a name says the file is not text, whatever its bytes look like.
fn is_binary_name(name: &str) -> bool {
    const BINARY: &[&str] = &[
        "png",
        "jpg",
        "jpeg",
        "gif",
        "webp",
        "tiff",
        "tif",
        "bmp",
        "ico",
        "avif",
        "heic",
        "pdf",
        "zip",
        "gz",
        "bz2",
        "xz",
        "zst",
        "7z",
        "rar",
        "tar",
        "jar",
        "war",
        "class",
        "so",
        "dylib",
        "dll",
        "exe",
        "o",
        "a",
        "lib",
        "wasm",
        "mp3",
        "mp4",
        "m4a",
        "wav",
        "flac",
        "ogg",
        "webm",
        "avi",
        "mov",
        "woff",
        "woff2",
        "ttf",
        "otf",
        "eot",
        "pyc",
        "pyd",
        "gguf",
        "safetensors",
        "bin",
        "dat",
        "db",
        "sqlite",
        "parquet",
        "lock",
    ];
    has_extension(name, BINARY)
}

#[cfg(test)]
mod tests {
    use super::{Format, Markup, Shape, Source, Unsupported, shape};

    /// A Word 97-2003 file's first sixteen bytes: the Compound File Binary
    /// signature, then the zeros its header continues with.
    fn compound_file() -> Vec<u8> {
        let mut bytes = vec![0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
        bytes.extend([0u8; 504]);
        bytes
    }

    #[test]
    fn a_rust_file_is_read_by_the_tree_sitter_bridge() {
        assert_eq!(
            shape("main.rs", b"fn main() {}\n"),
            Shape::Text(Format::Source(Source::Rust))
        );
    }

    #[test]
    fn json_and_xml_are_markup() {
        assert_eq!(
            shape("a.json", b"{}"),
            Shape::Text(Format::Markup(Markup::Json))
        );
        assert_eq!(
            shape("a.xml", b"<a/>"),
            Shape::Text(Format::Markup(Markup::Xml))
        );
    }

    #[test]
    fn a_text_file_without_a_known_format_is_prose() {
        assert_eq!(shape("notes.txt", b"hello\n"), Shape::Text(Format::Text));
        assert_eq!(shape("Makefile", b"all:\n"), Shape::Text(Format::Text));
    }

    #[test]
    fn a_binary_is_binary_by_its_bytes_or_its_name() {
        assert_eq!(shape("x.dat", b"\x89PNG"), Shape::Binary, "by extension");
        assert_eq!(shape("x", b"a\0b"), Shape::Binary, "by a NUL byte");
        assert_eq!(
            shape("x", &[0xff, 0xfe, 0x41]),
            Shape::Binary,
            "invalid UTF-8"
        );
    }

    #[test]
    fn a_legacy_word_document_is_recognised_as_unsupported_not_as_binary() {
        // A Word 97-2003 `.doc` is a Compound File Binary, and its header is
        // mostly NUL bytes. The NUL test made the whole file "binary" before
        // its format was ever looked at; the signature must win, and the
        // answer must be "a container nobody reads", so the tool can say so
        // instead of claiming there was no prose.
        let doc = compound_file();
        assert_eq!(
            shape("Руководство_пользователя.doc", &doc),
            Shape::Unsupported(Unsupported::CompoundFile),
        );
        assert!(
            !super::is_binary(&doc),
            "the NULs are the header's, not the file's"
        );
    }

    #[test]
    fn a_tar_container_is_not_misrouted_to_the_zip_reader() {
        let mut tar = vec![0u8; 512];
        tar[257..263].copy_from_slice(b"ustar\0");
        assert_eq!(shape("backup.tar", &tar), Shape::OtherContainer);
    }

    #[test]
    fn a_zip_is_a_container() {
        assert_eq!(
            shape("report.docx", b"PK\x03\x04rest"),
            Shape::Container,
            "by uast's own format registry"
        );
        assert!(
            !super::is_binary(b"PK\x03\x04\x00\xff"),
            "container signatures take precedence over binary bytes"
        );
    }
}
