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
}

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
pub fn shape(name: &str, bytes: &[u8]) -> Shape {
    if is_binary(bytes) || is_binary_name(name) {
        return Shape::Binary;
    }
    let format = FileFormat::of_path(name).or_else(|| FileFormat::of_magic(bytes));
    if format.as_ref().is_some_and(FileFormat::is_container) && !has_extension(name, &["json", "xml"])
    {
        return Shape::Container;
    }
    Shape::Text(text_format(name, format))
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
pub fn is_binary(bytes: &[u8]) -> bool {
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
        "png", "jpg", "jpeg", "gif", "webp", "tiff", "tif", "bmp", "ico", "avif", "heic", "pdf",
        "zip", "gz", "bz2", "xz", "zst", "7z", "rar", "tar", "jar", "war", "class", "so", "dylib",
        "dll", "exe", "o", "a", "lib", "wasm", "mp3", "mp4", "m4a", "wav", "flac", "ogg", "webm",
        "avi", "mov", "woff", "woff2", "ttf", "otf", "eot", "pyc", "pyd", "gguf", "safetensors",
        "bin", "dat", "db", "sqlite", "parquet", "lock",
    ];
    has_extension(name, BINARY)
}

#[cfg(test)]
mod tests {
    use super::{Format, Markup, Shape, Source, shape};

    #[test]
    fn a_rust_file_is_read_by_the_tree_sitter_bridge() {
        assert_eq!(
            shape("main.rs", b"fn main() {}\n"),
            Shape::Text(Format::Source(Source::Rust))
        );
    }

    #[test]
    fn json_and_xml_are_markup() {
        assert_eq!(shape("a.json", b"{}"), Shape::Text(Format::Markup(Markup::Json)));
        assert_eq!(shape("a.xml", b"<a/>"), Shape::Text(Format::Markup(Markup::Xml)));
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
        assert_eq!(shape("x", &[0xff, 0xfe, 0x41]), Shape::Binary, "invalid UTF-8");
    }

    #[test]
    fn a_zip_is_a_container() {
        assert_eq!(
            shape("report.docx", b"PK\x03\x04rest"),
            Shape::Container,
            "by uast's own format registry"
        );
    }
}
