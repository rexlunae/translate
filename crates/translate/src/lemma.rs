//! Reading a word form as its lemma, so that `is` finds the table's `be`.
//!
//! uast's translator replaces a word's lemma, and the lemma comes from
//! uast's own morphological layer, which analyses a whole sentence through
//! its lexicon — too heavy to run once per word, and too strict to run at all
//! on prose the lexicon does not know. This is the light stand-in the walk
//! uses for English forms: the regular inflections, and the irregular verbs
//! and comparatives a short table lists. A form this does not know is its own
//! lemma, which is exactly what the table needs for a word like `house`.
//!
//! It is deliberately narrow, and a caller whose words uast's lexicon does
//! know can bypass it by sealing the form itself.

/// The lemma of `word`, in lower case, when it differs from `word`.
pub fn lemma(word: &str) -> Option<&str> {
    if let Some((_, lemma)) = IRREGULAR.iter().find(|(form, _)| *form == word) {
        return Some(lemma);
    }
    regular(word)
}

/// Undoes a regular inflection — `-s`, `-es`, `-ed`, `-ing`, `-er`, `-est` —
/// when what is left is a base form this crate knows the table has.
///
/// English inflection cannot be undone by rule alone: `buses` is `bus` and
/// `houses` is `house`, but `chess` is not `ches`. So a candidate removed by a
/// rule only counts when the base it leaves is one of [`BASES`] — a closed
/// list of the words the built-in table translates, which is what this layer
/// exists for. Anything else is left as its own lemma.
fn regular(word: &str) -> Option<&'static str> {
    let mut candidates: Vec<String> = Vec::with_capacity(3);
    if let Some(stem) = word.strip_suffix("ies") {
        candidates.push(format!("{stem}y"));
    }
    if let Some(stem) = word.strip_suffix("es") {
        candidates.push(stem.to_string());
        candidates.push(stem.trim_end_matches('e').to_string());
    }
    if let Some(stem) = word.strip_suffix('s')
        && !word.ends_with("ss")
    {
        candidates.push(stem.to_string());
    }
    if let Some(stem) = word.strip_suffix("ing") {
        candidates.push(stem.to_string());
        candidates.push(format!("{stem}e"));
    }
    if let Some(stem) = word.strip_suffix("ed") {
        candidates.push(stem.to_string());
        candidates.push(format!("{stem}e"));
    }
    // `stopped` and `bigger` double their last letter.
    if let Some(stem) = word.strip_suffix("ed").or_else(|| word.strip_suffix("ing"))
        && stem.len() >= 2
        && stem.ends_with(stem.chars().nth_back(1)?)
    {
        candidates.push(stem[..stem.len() - 1].to_string());
    }
    if let Some(stem) = word.strip_suffix("er") {
        candidates.push(stem.to_string());
        if stem.len() >= 2 && stem.ends_with(stem.chars().nth_back(1)?) {
            candidates.push(stem[..stem.len() - 1].to_string());
        }
    }
    if let Some(stem) = word.strip_suffix("est") {
        candidates.push(stem.to_string());
        if stem.len() >= 2 && stem.ends_with(stem.chars().nth_back(1)?) {
            candidates.push(stem[..stem.len() - 1].to_string());
        }
    }
    candidates
        .iter()
        .find_map(|candidate| BASES.iter().find(|base| **base == candidate).copied())
}

/// The base forms the built-in table translates, and so the only bases a
/// regular rule is allowed to strip back to.
const BASES: &[&str] = &[
    "house", "big", "be", "casa", "grande", "ser", "Haus", "groß", "sein",
];

/// The irregular forms a regular rule would get wrong.
const IRREGULAR: &[(&str, &str)] = &[
    // Be, in every person and tense a sentence starts one with.
    ("am", "be"),
    ("is", "be"),
    ("are", "be"),
    ("was", "be"),
    ("were", "be"),
    ("been", "be"),
    ("being", "be"),
    // Have, do, go and the modals' relatives.
    ("has", "have"),
    ("had", "have"),
    ("having", "have"),
    ("does", "do"),
    ("did", "do"),
    ("done", "do"),
    ("doing", "do"),
    ("goes", "go"),
    ("went", "go"),
    ("gone", "go"),
    ("going", "go"),
    ("can", "can"),
    ("could", "can"),
    ("will", "will"),
    ("would", "will"),
    ("shall", "shall"),
    ("should", "shall"),
    ("may", "may"),
    ("might", "may"),
    ("must", "must"),
    // A few verbs every README has.
    ("made", "make"),
    ("said", "say"),
    ("saw", "see"),
    ("seen", "see"),
    ("took", "take"),
    ("taken", "take"),
    ("gave", "give"),
    ("given", "give"),
    ("got", "get"),
    ("gotten", "get"),
    ("brought", "bring"),
    ("bought", "buy"),
    ("kept", "keep"),
    ("left", "leave"),
    ("met", "meet"),
    ("ran", "run"),
    ("sent", "send"),
    ("spent", "spend"),
    ("told", "tell"),
    ("thought", "think"),
    ("wrote", "write"),
    ("written", "write"),
    ("built", "build"),
    ("lost", "lose"),
    ("found", "find"),
    ("held", "hold"),
    ("meant", "mean"),
    ("began", "begin"),
    ("begun", "begin"),
    ("chose", "choose"),
    ("chosen", "choose"),
    ("drew", "draw"),
    ("drawn", "draw"),
    ("fell", "fall"),
    ("fallen", "fall"),
    ("flew", "fly"),
    ("flown", "fly"),
    ("forgot", "forget"),
    ("forgotten", "forget"),
    ("heard", "hear"),
    ("knew", "know"),
    ("known", "know"),
    ("led", "lead"),
    ("paid", "pay"),
    ("read", "read"),
    ("rose", "rise"),
    ("risen", "rise"),
    ("sold", "sell"),
    ("sang", "sing"),
    ("sung", "sing"),
    ("sat", "sit"),
    ("slept", "sleep"),
    ("spoke", "speak"),
    ("spoken", "speak"),
    ("stood", "stand"),
    ("stole", "steal"),
    ("stolen", "steal"),
    ("swam", "swim"),
    ("swum", "swim"),
    ("taught", "teach"),
    ("threw", "throw"),
    ("thrown", "throw"),
    ("understood", "understand"),
    ("woke", "wake"),
    ("woken", "wake"),
    ("won", "win"),
    ("wore", "wear"),
    ("worn", "wear"),
    // Comparatives a regular `-er` rule would keep as their own lemma.
    ("better", "good"),
    ("best", "good"),
    ("worse", "bad"),
    ("worst", "bad"),
    ("more", "much"),
    ("most", "much"),
    ("less", "little"),
    ("least", "little"),
    ("farther", "far"),
    ("further", "far"),
    ("farthest", "far"),
    ("furthest", "far"),
    // Plurals no `-s` rule reaches.
    ("children", "child"),
    ("people", "person"),
    ("men", "man"),
    ("women", "woman"),
    ("feet", "foot"),
    ("teeth", "tooth"),
    ("mice", "mouse"),
    ("geese", "goose"),
    ("oxen", "ox"),
    ("indices", "index"),
    ("matrices", "matrix"),
    ("vertices", "vertex"),
    ("analyses", "analysis"),
    ("crises", "crisis"),
    ("data", "datum"),
    ("criteria", "criterion"),
    ("phenomena", "phenomenon"),
];

#[cfg(test)]
mod tests {
    use super::lemma;

    #[test]
    fn an_irregular_form_reads_as_its_lemma() {
        assert_eq!(lemma("is"), Some("be"));
        assert_eq!(lemma("written"), Some("write"));
        assert_eq!(lemma("children"), Some("child"));
    }

    #[test]
    fn a_word_that_is_its_own_lemma_has_none() {
        assert_eq!(lemma("house"), None);
        assert_eq!(lemma("colour"), None);
    }
}

#[cfg(test)]
mod regular_tests {
    use super::lemma;

    #[test]
    fn regular_inflections_of_known_bases_are_undone() {
        assert_eq!(lemma("houses"), Some("house"));
        assert_eq!(lemma("bigger"), Some("big"));
        assert_eq!(lemma("biggest"), Some("big"));
        assert_eq!(lemma("bigness"), None, "no base named bigness");
    }

    #[test]
    fn a_word_that_only_looks_inflected_is_left_alone() {
        assert_eq!(lemma("glass"), None, "it is not the word `glas`");
        assert_eq!(lemma("bus"), None);
        assert_eq!(lemma("houses"), Some("house"), "the base is in the table");
    }
}
