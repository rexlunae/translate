//! Finding the language the user is configured for.
//!
//! The same precedence the C library's `setlocale` uses, which is what every
//! desktop and shell has agreed on: `LC_ALL` decides everything when it is
//! set, `LC_CTYPE` decides the character handling (and so the language of
//! text) when it is set, and `LANG` answers when neither does. A value of `C`
//! or `POSIX` names no language at all, and neither does an empty value.

use std::collections::HashMap;

use crate::Language;
use crate::error::Error;

/// A language found in the environment, and the variable it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detected {
    language: Language,
    variable: &'static str,
}

impl Detected {
    /// The language the environment is configured for, read from
    /// [`std::env`].
    ///
    /// ```
    /// # // The test's own environment decides the result, so only the shape
    /// # // is asserted here.
    /// let detected = translate::detect::Detected::from_environment();
    /// let _ = detected;
    /// ```
    pub fn from_environment() -> Option<Self> {
        Self::from_lookup(std::env::vars_os().filter_map(|(key, value)| {
            Some((key.to_str()?.to_string(), value.to_str()?.to_string()))
        }))
        .ok()
        .flatten()
    }

    /// The language named by the first of `LC_ALL`, `LC_CTYPE` and `LANG`
    /// that names one, read from a lookup of variable names to values.
    ///
    /// The lookup is a function rather than a map so a caller can read the
    /// environment the way it wants — from the process, from a file, from a
    /// test's own table — without this crate holding the difference.
    pub fn from_lookup(
        lookup: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Option<Self>, Error> {
        let variables: HashMap<String, String> = lookup.into_iter().collect();
        for variable in ["LC_ALL", "LC_CTYPE", "LANG"] {
            let Some(value) = variables.get(variable).map(String::as_str) else {
                continue;
            };
            if let Some(language) = Self::parse(value, variable)? {
                return Ok(Some(language));
            }
        }
        Ok(None)
    }

    /// The language a locale value names: `es_ES.UTF-8` is `es-ES`,
    /// `sr_RS@latin` is `sr-RS`, `C` and `POSIX` name nothing.
    pub fn parse(value: &str, variable: &'static str) -> Result<Option<Self>, Error> {
        let Some(tag) = locale_to_tag(value) else {
            return Ok(None);
        };
        let language: Language = tag.parse()?;
        Ok(Some(Self { language, variable }))
    }

    /// The language.
    pub fn language(&self) -> &Language {
        &self.language
    }

    /// The environment variable it came from: `LC_ALL`, `LC_CTYPE` or `LANG`.
    pub fn variable(&self) -> &'static str {
        self.variable
    }
}

impl std::fmt::Display for Detected {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.language.as_str())
    }
}

/// The BCP 47 tag a POSIX locale value names, or `None` when it names no
/// language: `C`, `POSIX`, and the empty string are all "no locale".
///
/// A locale is `language[_territory][.codeset][@modifier]`, so the codeset is
/// dropped (`.UTF-8`, `.iso88591`), the region keeps its separator as a tag
/// subtag (`es_ES` is `es-ES`), and a modifier becomes a variant (`ca_ES@valencia`
/// is `ca-ES-valencia`).
fn locale_to_tag(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || matches!(value, "C" | "POSIX") {
        return None;
    }
    let (base, modifier) = match value.split_once('@') {
        Some((base, modifier)) => (base, Some(modifier)),
        None => (value, None),
    };
    let base = base.split_once('.').map_or(base, |(base, _)| base);
    let mut tag = base.replace('_', "-");
    if let Some(modifier) = modifier.filter(|modifier| !modifier.is_empty()) {
        tag.push('-');
        tag.push_str(modifier);
    }
    Some(tag)
}

#[cfg(test)]
mod tests {
    use super::{Detected, locale_to_tag};

    #[test]
    fn a_locale_value_becomes_a_tag() {
        assert_eq!(locale_to_tag("es_ES.UTF-8").as_deref(), Some("es-ES"));
        assert_eq!(locale_to_tag("en_US").as_deref(), Some("en-US"));
        assert_eq!(locale_to_tag("sr_RS@latin").as_deref(), Some("sr-RS-latin"));
        assert_eq!(locale_to_tag("ja_JP.utf8").as_deref(), Some("ja-JP"));
        assert_eq!(locale_to_tag("de").as_deref(), Some("de"));
        assert_eq!(locale_to_tag("C"), None);
        assert_eq!(locale_to_tag("POSIX"), None);
        assert_eq!(locale_to_tag(""), None);
    }

    #[test]
    fn the_first_variable_that_names_a_language_decides() {
        let detected = Detected::from_lookup([
            ("LC_ALL".to_string(), "C".to_string()),
            ("LC_CTYPE".to_string(), "de_DE.UTF-8".to_string()),
            ("LANG".to_string(), "ja_JP.UTF-8".to_string()),
        ])
        .expect("no error")
        .expect("a language");
        assert_eq!(detected.language().as_str(), "de-DE");
        assert_eq!(detected.variable(), "LC_CTYPE");
    }
}

#[cfg(test)]
mod probe {
    #[test]
    fn detection_of_a_lexicon_word() {
        let analysis = uast_grammar::NaturalLanguageParser::parse("The colour was learnt quickly.");
        println!(
            "decided={} best={:?} hypotheses={}",
            analysis.is_decided(),
            analysis.best().map(|b| b.tag().to_string()),
            analysis.hypotheses.len()
        );
        let analysis = uast_grammar::NaturalLanguageParser::parse("The house is big.");
        println!(
            "house: decided={} best={:?}",
            analysis.is_decided(),
            analysis.best().map(|b| b.tag().to_string())
        );
    }
}

#[cfg(test)]
mod russian_release_tests {
    #[test]
    fn a_builtin_sentence_is_not_overruled_by_extra_seed_lexicons() {
        let reader = crate::ProseReader::new();
        let detected = reader.detect("The house is big.");
        assert_eq!(
            detected.map(|language| language.to_string()),
            Some("en".to_string())
        );
    }

    #[test]
    fn the_cyrillic_company_name_is_detected_from_russian_lexical_evidence() {
        let reader = crate::ProseReader::new();
        let text = "Общество с ограниченной ответственностью «ИБС Экспертиза»";
        let detected = reader.detect(text);
        assert!(detected.is_some_and(|language| language.language().as_str() == "ru"));
    }

    #[test]
    fn russian_is_a_registered_language_with_a_uast_profile() {
        let russian: crate::Language = "ru".parse().expect("Russian is registered");
        assert!(crate::profiles::of(&russian).is_some());
        assert!(
            uast_grammar::Catalog::builtin()
                .languages
                .iter()
                .any(|language| language.code == *russian.tag())
        );
        assert!(!uast_grammar::Catalog::seed_russian().lexicon.is_empty());
    }
}
