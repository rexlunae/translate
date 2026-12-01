//! A language as this crate names it: a BCP 47 tag, plus the question the
//! crate asks of it most often — whether one name covers another.
//!
//! The tag is uast's own [`LanguageTag`], which parses, normalizes and
//! compares tags (`ES` reads as `es`, `es-Latn-ES` keeps its script and
//! region). This newtype adds the one thing a translator needs on top of
//! equality: a bare `pt` must match a configured `pt-BR` when a source is
//! detected, and a configured `pt-BR` must not match a detected `pt`.

use std::fmt;
use std::str::FromStr;

use uast_grammar::LanguageTag;

use crate::Error;

/// A natural language, or a dialect of one.
///
/// ```rust
/// use translate::Language;
///
/// let configured: Language = "pt-BR".parse().expect("a tag");
/// assert_eq!(configured.as_str(), "pt-BR");
/// assert_eq!(configured.language().as_str(), "pt");
///
/// // A bare language covers its dialects; a dialect does not cover its parent.
/// assert!("pt".parse::<Language>().expect("a tag").covers(&configured));
/// assert!(!"pt-PT".parse::<Language>().expect("a tag").covers(&configured));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Language(LanguageTag);

impl Language {
    /// The tag as the world writes it: `en`, `pt-BR`, `zh-Hant-TW`.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The tag itself, for the uast calls that take one.
    pub fn tag(&self) -> &LanguageTag {
        &self.0
    }

    /// The tag without its script, region or variants: `zh-Hant-TW` becomes
    /// `zh`.
    pub fn language(&self) -> Self {
        let tag = self.as_str();
        let end = tag
            .char_indices()
            .find(|(_, character)| *character == '-')
            .map_or(tag.len(), |(at, _)| at);
        Self(tag[..end].parse().unwrap_or_else(|_| self.0.clone()))
    }

    /// Whether `self` names the same language as `other`, with `self` the
    /// broader name: `pt` covers `pt-BR`, and `pt-BR` covers `pt-BR`.
    ///
    /// This is the question "the configured language for the current user"
    /// answers with a dialect: a user configured for `pt-BR` reading `pt`
    /// text is reading their own language, and a `pt-PT` user reading `pt`
    /// text into `pt-BR` is not.
    pub fn covers(&self, other: &Self) -> bool {
        let (mine, theirs) = (self.as_str(), other.as_str());
        mine == theirs
            || (theirs.starts_with(mine)
                && theirs.as_bytes().get(mine.len()).copied() == Some(b'-'))
    }
}

impl FromStr for Language {
    type Err = Error;

    fn from_str(source: &str) -> Result<Self, Self::Err> {
        let tag: LanguageTag = source
            .parse()
            .map_err(|error| Error::language(source, error))?;
        Ok(Self(tag))
    }
}

impl From<LanguageTag> for Language {
    fn from(value: LanguageTag) -> Self {
        Self(value)
    }
}

impl TryFrom<&LanguageTag> for Language {
    type Error = Error;

    fn try_from(value: &LanguageTag) -> Result<Self, Self::Error> {
        Ok(Self(value.clone()))
    }
}

impl fmt::Display for Language {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[cfg(test)]
mod quick {
    #[test]
    fn equality() {
        let en: super::Language = "en".parse().unwrap();
        let es: super::Language = "es".parse().unwrap();
        assert_ne!(en, es);
        assert!(!en.covers(&es));
        assert!(en == "en".parse::<super::Language>().unwrap());
    }
}
