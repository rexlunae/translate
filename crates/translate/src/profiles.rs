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
    LanguageProfile::for_language(language.tag())
}

/// How `language` spells a number: `3,775.56` in English is `3.775,56` in
/// Spanish. A language uast has no profile for spells numbers as the source
/// did, which leaves the value alone rather than guessing at it.
pub fn number_format(language: &Language) -> NumberFormat {
    of(language).map_or_else(NumberFormat::ungrouped, |profile| profile.numbers)
}

/// The languages uast has a profile for, for a help message or a report.
pub fn languages() -> Vec<Language> {
    LanguageProfile::languages()
        .into_iter()
        .map(Language::from)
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
    fn uast_profiles_builtin_languages_for_this_translator() {
        assert_eq!(languages().len(), 840);
        for code in [
            "ru", "fr", "ca", "pt", "ro", "nl", "af", "sv", "nb", "da", "is", "cy", "ga", "eu",
            "pl", "cs", "sk", "sl", "hr", "sr", "bg", "mk", "uk", "be", "lt", "lv", "sq", "el",
            "hy", "ka", "fi", "et", "hu", "tr", "az", "kk", "ky", "uz", "tk", "tt", "mn", "hi",
            "mr", "gu", "pa", "ne", "or", "ur", "bn", "si", "ta", "te", "ml", "kn", "fa", "tg",
            "ps", "ku", "mt", "he", "am", "so", "om", "my", "th", "lo", "km", "vi", "ms", "tl",
            "ceb", "jv", "su", "mg", "mi", "sm", "to", "fj", "qu", "gn", "ht", "ha", "yo", "ig",
            "wo", "zu", "rw", "sn", "ny", "ln", "sc", "fy", "fo", "oc", "br", "ba", "cv", "lg",
            "kl", "ay", "gd", "gl", "se", "kab", "ki", "ak", "ee", "sah", "os", "yi", "rm", "co",
            "gv", "kw", "chm", "udm", "kv", "bua", "ff", "nah", "ast", "hsb", "tet", "bem", "tum",
            "ug", "ce", "ab", "tyv", "myv", "an", "scn", "dsb", "csb", "krl", "mdf", "xal", "alt",
            "sg", "war", "vec", "wa", "szl", "rue", "av", "lez", "inh", "kaa", "gag", "dv", "iu",
            "syr", "nap", "srn", "kri", "min", "ace", "ban", "hil", "pam", "bo", "ilo", "bik",
            "pag", "mad", "fur", "pms", "lmo", "bm", "ts", "sat", "zgh", "tn", "st", "ve", "efi",
            "mos", "fon", "bug", "lij", "nqo", "ii", "dz", "ext", "pap", "luo", "din", "kmb",
            "umb", "tiv", "cop", "vai", "arn", "nds", "gsw", "pcd", "frp", "krc", "kum", "nog",
            "lis", "bax", "dyu", "sus", "snk", "vls", "li", "ch", "bbc", "bi", "got", "lep", "sd",
            "ks", "mai", "bho", "kok", "new", "kha", "lus", "lif", "tdd", "ty", "ss", "nd", "kg",
            "kr", "hz", "mh", "oj", "blt", "cjm", "rn", "lu", "ng", "kj", "ik", "gil", "ho", "nr",
            "nod", "mid", "bal", "brh", "zza", "ady", "kjh", "vep", "smn", "lzz", "smp", "sjo",
            "crh", "cjs", "kca", "mns", "sma", "smj", "sms", "liv", "phn", "otk", "izh", "vot",
            "olo", "ket", "esu", "ale", "ckt", "niv", "non", "cu", "yrk", "sel", "evn", "lud",
            "kpy", "jam", "mfe", "crs", "sga", "peo", "nso", "hmn", "guc", "shp", "mzn", "glk",
            "nio", "eve", "akk", "egy", "la", "sa", "ang", "yua", "lkt", "iba", "sco", "dar",
            "xpr", "xng", "sux", "fro", "goh", "quc", "cho", "mic", "lbe", "rup", "kaw", "sas",
            "mak", "btx", "osn", "mag", "omr", "chk", "lld", "tab", "ae", "arc", "fuf", "osa",
            "mni", "bjn", "pon", "pau", "sid", "nus", "rhg", "ccp", "mro", "uga", "ett", "xsa",
            "srr", "wal", "kos", "yap", "srb", "bsq", "syl", "kyu", "pal", "sog", "hoc", "men",
            "xlc", "naq", "pi", "pgd", "saz", "dgo", "esg", "nnp", "txg", "bku", "hnn", "tbw",
            "xcr", "xld", "hlu", "xmr", "xna", "xmn", "wsg", "rej", "khb", "aho", "xco", "xzh",
            "zkt", "mww", "hnj", "ctd", "hmd", "oui", "txo", "nst", "udi", "grc", "lab", "gmy",
            "dmf", "cmg", "unr", "skr", "mjl", "kfr", "kmr", "nwc", "als", "hsn", "khk", "elx",
            "mwr", "koi", "ohu", "pmh", "psu", "xnr", "anp", "syc", "oar", "tmr", "sbn", "ecy",
            "aae", "tcy", "mdr", "omy", "xbc", "xme", "onw", "lzh", "ved", "bfq", "enm", "yol",
            "aln", "bap", "gvr", "suz", "wof", "kfq", "kfa", "frm", "fil", "xh", "lb", "nn", "tpi",
            "ckb", "awa", "hne", "bgc", "shn", "mnw", "aa", "yue", "nan", "bar", "luy", "kam",
            "nyn", "ach", "kfy", "gbm", "sdh", "wuu", "hak", "tzm", "quz", "frr", "ewo", "cgg",
            "mer", "teo", "gcf", "shi", "rif", "gan", "cdo", "cjy", "mnp", "dhd", "mtr", "bfy",
            "bns", "tw", "fuv", "bci", "lua", "vmw", "yao", "kln", "bgq", "mup", "bhb", "bs",
            "pnb", "rwr", "kru", "gon", "dag", "bin", "xog", "loz", "ksw", "toi", "nyo", "mas",
            "gaa", "kac", "brx", "grt", "trp", "cnh", "ndc", "nzi", "ttj", "guz", "dav", "gur",
            "kcg", "ann", "pwo", "ibb", "kqn", "mdh", "mrw", "tsg", "gor", "nia", "tzo", "tzh",
            "mam", "kek", "cak", "lhu", "ahk", "miq", "cni", "agr", "gym", "yrl", "quh", "ayr",
            "gug", "akl", "kjb", "ixl", "poh", "jac", "bew", "quy", "qvi", "bzd", "jiv", "zap",
            "mix", "ote", "maz", "nhe", "nhw", "kwi", "cof", "cbi", "gnw", "tvl", "niu", "rar",
            "wls", "fud", "hif", "pis", "meu", "mcf", "cub", "wbp", "pjt", "aer", "tiw", "kjs",
            "enq", "mel", "tue", "sja", "des", "kue", "gup", "mwp", "djr", "rop", "gcr", "acf",
            "ktu", "gvf", "awb", "kpe", "tem", "dua", "bas", "bum", "fan", "ebu", "ksb", "seh",
            "zdj", "mgh", "sbp", "bez", "asa", "rof", "jmc", "lag", "lgg", "lun", "tuv", "adh",
            "alz", "kdi", "lue", "yav", "bss", "bfd", "bkm", "swb", "wni", "wlc", "saq", "vun",
            "rwk", "mgo", "agq", "nnh", "jgo", "ybb", "bbj", "kjp", "blk", "rki", "cfm", "tcz",
            "njm", "njo", "nsm", "nmf", "njh", "ljp", "mui", "btd", "bts", "btm", "sda", "krj",
            "msb", "sgd", "ami", "bra", "bjj", "wbr", "lmn", "sjp", "rkt", "ctg", "gju", "hno",
            "dty", "kxu", "kxv", "mjt", "yeu", "khr", "mtq", "kjg", "kdt", "bdq", "pbv", "tts",
            "sou", "za", "pcc", "kmc", "swi", "nut", "tyz", "lic", "twh", "lrc", "bqi", "luz",
            "tly", "haz", "qxq", "slr", "sce", "mjg", "dta", "kbd", "rut", "tkr", "vro", "sjd",
            "sje", "kpv", "itl", "gld", "ulc", "taq", "thv", "ttq", "jbn", "yaq", "tar", "ood",
            "hop", "tzj", "apu", "bba", "kbp", "dga", "kss", "gba", "sba", "cpu", "pib", "com",
            "shh", "kpc", "bwi", "cot", "kaq", "cbr", "guq", "quv", "mhc", "bqm", "mxh", "cko",
            "kpo", "mbu", "ksf", "baf", "ngn", "nwe", "eko", "nnb", "nym", "pbb", "kbc", "xav",
            "bor", "cax", "suk", "nyk", "kiz", "sbs", "kde", "mwn", "nyy", "cjk", "kng", "yey",
            "rim", "gog", "cwe", "kdc", "vid", "gay", "kvr", "mkn", "abs", "xmm", "nij", "kxd",
            "mhy", "tay", "pwn", "trv", "pyu", "bnn", "szy", "tao", "bcl", "mrn", "ivb", "kqe",
            "dob", "mjw", "njz", "adi", "apt", "taj", "tdg", "sip", "bft", "lbj", "tsj", "bru",
            "brv", "pac", "sed", "cma", "kew", "yss", "kpr", "nco", "kcb", "sck", "hoj", "gbl",
            "vas", "dub", "bfz", "kfc", "kfb", "pci", "pcj", "fub", "ffm", "fuc", "fue", "fuq",
            "fuh", "knc", "kby", "bwr", "bol", "ngi", "anc", "mfi", "moz", "maf", "xsm", "kus",
            "bim", "bud", "bqc", "djm", "dts", "mdd", "tui", "mua", "krs", "gbg", "bjo", "krw",
            "bta", "eo",
        ] {
            assert!(of(&language(code)).is_some(), "missing profile for {code}");
        }
    }
}
