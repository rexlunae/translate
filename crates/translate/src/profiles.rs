//! uast's language profiles, looked up by language.
//!
//! A profile is what a language does with a clause, a noun and a number:
//! where a word stands, what inflection it takes, and — the part this crate
//! leans on — how it spells a number. uast holds one constructor per language
//! it knows, and this module is the lookup from a [`Language`] to the one
//! that constructor makes, so a caller never has to name a constructor.

use uast_grammar::{LanguageProfile, NumberFormat};

use crate::Language;

/// uast's profile for `language`, matching a dialect to its bare language
/// (`es-ES` reads as Spanish), or `None` when uast has no profile for it.
pub fn of(language: &Language) -> Option<LanguageProfile> {
    Some(match language.language().as_str() {
        "en" => LanguageProfile::english(),
        "es" => LanguageProfile::spanish(),
        "de" => LanguageProfile::german(),
        "ja" => LanguageProfile::japanese(),
        "zh" => LanguageProfile::chinese(),
        "ko" => LanguageProfile::korean(),
        "id" => LanguageProfile::indonesian(),
        "sw" => LanguageProfile::swahili(),
        "ar" => LanguageProfile::arabic(),
        "ru" => LanguageProfile::russian(),
        _ => return None,
    })
}

/// How `language` spells a number: `3,775.56` in English is `3.775,56` in
/// Spanish. A language uast has no profile for spells numbers as the source
/// did, which leaves the value alone rather than guessing at it.
pub fn number_format(language: &Language) -> NumberFormat {
    of(language).map_or_else(NumberFormat::ungrouped, |profile| profile.numbers)
}

/// The languages uast has a profile for, for a help message or a report.
pub fn languages() -> Vec<Language> {
    ["en", "es", "de", "ja", "zh", "ko", "id", "sw", "ar", "ru"]
        .into_iter()
        .filter_map(|tag| tag.parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{languages, number_format, of};

    fn language(tag: &str) -> crate::Language {
        tag.parse().expect("a tag")
    }

    #[test]
    fn a_dialect_reads_as_its_bare_language() {
        assert_eq!(
            number_format(&language("es-ES")),
            number_format(&language("es"))
        );
        assert_eq!(of(&language("es-ES")), of(&language("es")));
    }

    #[test]
    fn spanish_and_english_disagree_about_a_fraction() {
        assert_eq!(number_format(&language("en")).decimal_separator, '.');
        assert_eq!(number_format(&language("es")).decimal_separator, ',');
    }

    #[test]
    fn uast_profiles_ten_languages_for_this_translator() {
        assert_eq!(languages().len(), 10);
        assert!(of(&language("ru")).is_some());
    }
}
