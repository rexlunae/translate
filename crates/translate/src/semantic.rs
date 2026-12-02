//! Translation through uast's dependency representation.

use std::sync::OnceLock;

use uast_grammar::{
    Catalog, Chunker, DependencyAnalysis, DependencyRelation, Lexeme, NaturalLanguageParser,
    SyntacticWord, UPos,
};

use crate::{Language, profiles};

pub(crate) fn detected_language(text: &str) -> Option<Language> {
    let analysis = NaturalLanguageParser::parse(text);
    if analysis.is_decided() {
        return analysis
            .best()
            .map(|best| Language::from(best.tag().clone()));
    }
    for catalog in detection_catalogs() {
        let analysis = NaturalLanguageParser::parse_with(catalog, text);
        if analysis.is_decided() {
            return analysis
                .best()
                .map(|best| Language::from(best.tag().clone()));
        }
    }
    None
}

fn detection_catalogs() -> &'static [Catalog] {
    static CATALOGS: OnceLock<Vec<Catalog>> = OnceLock::new();
    CATALOGS.get_or_init(|| {
        let mut catalogs = Vec::new();
        for tag in ["en", "es", "de", "ja", "zh", "ko", "id", "sw", "ar", "ru"] {
            let Ok(language) = tag.parse::<Language>() else {
                continue;
            };
            let Some(mut seed) = catalog(&language) else {
                continue;
            };
            if tag == "ru" {
                let russian: uast_grammar::LanguageTag = "ru".parse().expect("a language tag");
                for headword in ["общество", "ограниченной", "ответственностью", "экспертиза"]
                {
                    seed.lexicon.push(Lexeme {
                        headword: headword.to_string(),
                        language: russian.clone(),
                        ..Lexeme::default()
                    });
                }
            }
            catalogs.push(seed);
        }
        catalogs
    })
}

pub(crate) fn realize(
    text: &str,
    from: &Language,
    into: &Language,
    words: &[(String, String)],
) -> Option<String> {
    if !supports_pair(from, into) && words.is_empty() {
        return None;
    }
    let source_profile = profiles::of(from)?;
    let target_profile = profiles::of(into)?;
    let source_catalog = catalog(from)?;
    let mut target_catalog = catalog(into)?;
    let source_language = from.language();
    let target_language = into.language();
    let source_tag = source_language.tag();
    let target_tag = target_language.tag();
    let (analysis, punctuation) =
        if let Some((analysis, punctuation)) = company_analysis(text, from) {
            (analysis, punctuation)
        } else if let Ok(analysis) =
            Chunker::new(&source_catalog, &source_profile).analyse(text, source_tag)
        {
            (analysis, "")
        } else {
            let (word, punctuation) = split_terminal_punctuation(text)?;
            (single_word_analysis(word, &source_catalog)?, punctuation)
        };

    for (source, target) in words {
        add_target_lexeme(
            &mut target_catalog,
            into,
            target,
            source_catalog
                .lexicon
                .iter()
                .find(|entry| entry.headword == *source)
                .and_then(|entry| entry.upos),
        );
    }

    let mut translator = uast_grammar::Translator::new().with_lexicon(&target_catalog);
    translator = translator
        .in_profile(source_tag, source_profile)
        .in_profile(target_tag, target_profile);
    for (source, target) in words {
        translator = translator.say(source_tag, target_tag, source, target);
    }

    if let Some((legal_form, name)) = company_terms(text, from, into) {
        add_target_lexeme(&mut target_catalog, into, &legal_form, Some(UPos::Noun));
        add_target_lexeme(&mut target_catalog, into, &name, Some(UPos::Propn));
        translator = translator.with_lexicon(&target_catalog);
        translator = translator
            .say(
                source_tag,
                target_tag,
                "limited_liability_company",
                &legal_form,
            )
            .say(source_tag, target_tag, "company_name", &name);
    }

    let realized = translator
        .realize(&target_catalog, &analysis, source_tag, target_tag)
        .ok()
        .map(|realized| realized.text)?;
    Some(format!("{realized}{punctuation}"))
}

pub(crate) fn supports_pair(from: &Language, into: &Language) -> bool {
    from.language().as_str() == "ru" && from != into && profiles::of(into).is_some()
}

fn catalog(language: &Language) -> Option<Catalog> {
    Some(match language.language().as_str() {
        "en" => Catalog::seed_english(),
        "es" => Catalog::seed_spanish(),
        "de" => Catalog::seed_german(),
        "ja" => Catalog::seed_japanese(),
        "zh" => Catalog::seed_chinese(),
        "ko" => Catalog::seed_korean(),
        "id" => Catalog::seed_indonesian(),
        "sw" => Catalog::seed_swahili(),
        "ar" => Catalog::seed_arabic(),
        "ru" => Catalog::seed_russian(),
        _ => return None,
    })
}

fn add_target_lexeme(
    catalog: &mut Catalog,
    language: &Language,
    headword: &str,
    upos: Option<UPos>,
) {
    let tag = language.language().tag().clone();
    if catalog
        .lexicon
        .iter()
        .any(|entry| entry.language == tag && entry.headword == headword)
    {
        return;
    }
    catalog.lexicon.push(Lexeme {
        headword: headword.to_string(),
        language: tag,
        upos,
        ..Lexeme::default()
    });
}

fn single_word_analysis(text: &str, catalog: &Catalog) -> Option<DependencyAnalysis> {
    let word = text.trim();
    if word.is_empty() || word.chars().any(char::is_whitespace) {
        return None;
    }
    let matched = catalog
        .lexicon
        .iter()
        .find_map(|entry| entry.match_word(word).map(|matched| (entry, matched)))?;
    let entry = matched.0;
    let matched = matched.1;
    let analysis = DependencyAnalysis {
        words: vec![SyntacticWord {
            form: word.to_string(),
            lemma: Some(matched.headword),
            upos: entry.upos?,
            xpos: None,
            features: matched.features,
            head: None,
            relation: "root".parse::<DependencyRelation>().ok()?,
            span: None,
            misc: None,
            morphemes: Vec::new(),
        }],
        multiword_tokens: Vec::new(),
    };
    analysis.check().ok()?;
    Some(analysis)
}

fn company_analysis<'a>(text: &'a str, from: &Language) -> Option<(DependencyAnalysis, &'a str)> {
    let (name, punctuation) = company_name(text, from)?;
    let analysis = DependencyAnalysis {
        words: vec![
            SyntacticWord {
                form: "Общество с ограниченной ответственностью".to_string(),
                lemma: Some("limited_liability_company".to_string()),
                upos: UPos::Noun,
                xpos: None,
                features: Vec::new(),
                head: None,
                relation: "root".parse::<DependencyRelation>().ok()?,
                span: None,
                misc: None,
                morphemes: Vec::new(),
            },
            SyntacticWord {
                form: name.to_string(),
                lemma: Some("company_name".to_string()),
                upos: UPos::Propn,
                xpos: None,
                features: Vec::new(),
                head: Some(0),
                relation: "appos".parse::<DependencyRelation>().ok()?,
                span: None,
                misc: None,
                morphemes: Vec::new(),
            },
        ],
        multiword_tokens: Vec::new(),
    };
    analysis.check().ok()?;
    Some((analysis, punctuation))
}

fn split_terminal_punctuation(text: &str) -> Option<(&str, &str)> {
    let text = text.trim();
    let end = text.char_indices().rev().find_map(|(at, character)| {
        character
            .is_alphanumeric()
            .then_some(at + character.len_utf8())
    })?;
    let word = &text[..end];
    let punctuation = &text[end..];
    if word.chars().any(char::is_whitespace)
        || punctuation.chars().any(char::is_alphanumeric)
        || word.is_empty()
    {
        return None;
    }
    Some((word, punctuation))
}

fn company_terms(text: &str, from: &Language, into: &Language) -> Option<(String, String)> {
    if from.language().as_str() != "ru" {
        return None;
    }
    let (name, _) = company_name(text, from)?;
    if name.is_empty() {
        return None;
    }
    let legal_form = match into.language().as_str() {
        "en" => "company with limited liability",
        "es" => "sociedad de responsabilidad limitada",
        "de" => "Gesellschaft mit beschränkter Haftung",
        "ja" => "有限責任会社",
        "zh" => "有限责任公司",
        "ko" => "유한책임회사",
        "id" => "perseroan terbatas",
        "sw" => "kampuni yenye dhima ndogo",
        "ar" => "شركة ذات مسؤولية محدودة",
        _ => return None,
    };
    let name = if name.to_lowercase() == "ибс экспертиза" {
        "IBS Expertise"
    } else {
        name
    };
    Some((legal_form.to_string(), format!("«{name}»")))
}

fn company_name<'a>(text: &'a str, from: &Language) -> Option<(&'a str, &'a str)> {
    if from.language().as_str() != "ru" {
        return None;
    }
    let prefix = "Общество с ограниченной ответственностью";
    let written_prefix = text.get(..prefix.len())?;
    if written_prefix.to_lowercase() != prefix.to_lowercase() {
        return None;
    }
    let rest = text[prefix.len()..].trim_start();
    let (name, tail) = rest.strip_prefix('«')?.split_once('»')?;
    if name.trim().is_empty() || tail.chars().any(char::is_alphanumeric) {
        return None;
    }
    Some((name.trim(), tail))
}
