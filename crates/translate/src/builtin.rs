//! The lemma mappings the built-in translator knows.
//!
//! These are the semantic transfer pairs available between profiled
//! languages — a deliberately small demo table, not a general dictionary.
//! uast's `Translator` looks up each word's **lemma**, so the keys are base
//! forms (`be`, not `is`), not surface inflections.
//!
//! Every entry is `(from, into, [(source lemma, target lemma)])`. It is
//! deliberately small: callers with a real lexicon seal it with
//! [`Translator::seal`](crate::Translator::seal).
//!
//! Function words can be transferred too: uast's target realizer uses the
//! dependency structure and target lexicon to choose their inflected forms
//! and agreement.

/// One direction's words: source language, target language, and the pairs.
pub type Builtin = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// Every direction the built-in translator speaks.
pub const WORDS: &[Builtin] = &[
    (
        "en",
        "es",
        &[
            ("the", "el"),
            ("house", "casa"),
            ("big", "grande"),
            ("be", "ser"),
        ],
    ),
    (
        "es",
        "en",
        &[("casa", "house"), ("grande", "big"), ("ser", "be")],
    ),
    (
        "en",
        "de",
        &[("house", "Haus"), ("big", "groß"), ("be", "sein")],
    ),
    ("de", "en", &[("Haus", "house"), ("groß", "big")]),
    ("en", "ja", &[("house", "家"), ("big", "大きい")]),
    ("ja", "en", &[("家", "house"), ("大きい", "big")]),
    ("en", "zh", &[("house", "房子"), ("big", "大")]),
    ("zh", "en", &[("房子", "house"), ("大", "big")]),
    ("en", "ko", &[("house", "집"), ("big", "크다")]),
    ("ko", "en", &[("집", "house"), ("크다", "big")]),
    ("en", "id", &[("house", "rumah"), ("big", "besar")]),
    ("id", "en", &[("rumah", "house"), ("besar", "big")]),
    ("en", "sw", &[("house", "nyumba"), ("big", "kubwa")]),
    ("sw", "en", &[("nyumba", "house"), ("kubwa", "big")]),
    ("en", "ar", &[("house", "بيت"), ("big", "كبير")]),
    ("ar", "en", &[("بيت", "house"), ("كبير", "big")]),
];
