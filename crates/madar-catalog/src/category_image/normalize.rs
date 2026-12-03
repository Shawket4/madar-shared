//! How a name is read before it is matched: one folding for the catalogue's
//! terms and for the names a shop typed, so both sides of every comparison
//! went through the same steps.
//!
//! 1. Lower case.
//! 2. Letters folded: Latin accents to the bare letter (`é` → `e`); Arabic
//!    alef and hamza forms to the bare letter (`أ إ آ ٱ` → `ا`, `ؤ` → `و`,
//!    `ئ` → `ي`, a lone `ء` dropped), taa marbuta to haa (`ة` → `ه`), alef
//!    maqsura to yaa (`ى` → `ي`), the Persian kaf and yaa to the Arabic ones;
//!    diacritics, tatweel and invisible marks dropped; Arabic-Indic and
//!    Eastern digits to ASCII digits; apostrophes dropped (`kid's` → `kids`).
//! 3. Everything that is not a letter or a digit ends a word. The characters
//!    that LIST things (`&`, `+`, `/`, `,`, `،`, `;`, `|`, a dash between
//!    spaces, a long dash) are kept as a [`Tok::Coord`]; so are the words
//!    `and`, `or`, `و` and `او`.
//! 4. Each word: the Arabic definite article (`ال`, and `لل`) is dropped; an
//!    English plural is folded to one stem with its singular (`juices` →
//!    `juice`, `sandwiches` → `sandwich`, `pastries`/`pastry`,
//!    `smoothies`/`smoothie` → one stem).
//!
//! An Arabic `و` written onto the next word (`قهوة وشاي`) is split off by the
//! matcher, which knows the words that start with a `و` of their own (`وافل`).

/// One piece of a normalised name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tok {
    Word(String),
    /// Something that lists: `&`, `and`, `و`, a comma, a slash.
    Coord,
}

enum Fold {
    Keep(char),
    Drop,
    Space,
    Coord,
    /// A hyphen: a list mark between spaces, a word break inside a word.
    Hyphen,
}

fn fold_char(c: char) -> Fold {
    match c {
        // Latin accents.
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => Fold::Keep('a'),
        'ç' => Fold::Keep('c'),
        'è' | 'é' | 'ê' | 'ë' | 'ē' => Fold::Keep('e'),
        'ì' | 'í' | 'î' | 'ï' | 'ī' => Fold::Keep('i'),
        'ñ' => Fold::Keep('n'),
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' => Fold::Keep('o'),
        'ù' | 'ú' | 'û' | 'ü' | 'ū' => Fold::Keep('u'),
        // Arabic letter forms.
        'أ' | 'إ' | 'آ' | 'ٱ' => Fold::Keep('ا'),
        'ؤ' => Fold::Keep('و'),
        'ئ' | 'ى' | 'ی' => Fold::Keep('ي'),
        'ة' | 'ۀ' => Fold::Keep('ه'),
        'ک' => Fold::Keep('ك'),
        'ء' => Fold::Drop,
        // Diacritics (fathatan … sukun and the marks after it), the
        // superscript alef, tatweel.
        '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{0640}' => Fold::Drop,
        // Zero-width and direction marks.
        '\u{200B}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2066}'..='\u{2069}'
        | '\u{FEFF}' => Fold::Drop,
        // Digits.
        '\u{0660}'..='\u{0669}' => digit(c, '\u{0660}'),
        '\u{06F0}'..='\u{06F9}' => digit(c, '\u{06F0}'),
        // Apostrophes belong to their word.
        '\'' | '’' | '‘' | '`' | 'ʼ' => Fold::Drop,
        // What lists.
        '&' | '+' | '/' | '\\' | ',' | '،' | ';' | '؛' | '|' | '•' | '·' | '–' | '—' => {
            Fold::Coord
        }
        '-' => Fold::Hyphen,
        c if c.is_alphanumeric() => Fold::Keep(c),
        _ => Fold::Space,
    }
}

fn digit(c: char, zero: char) -> Fold {
    let n = (c as u32).saturating_sub(zero as u32);
    Fold::Keep(char::from_digit(n, 10).unwrap_or('0'))
}

/// The words of `s`, folded, with the list marks kept.
pub(crate) fn tokens(s: &str) -> Vec<Tok> {
    let mut out: Vec<Tok> = Vec::new();
    let mut word = String::new();
    let lower: Vec<char> = s.chars().flat_map(char::to_lowercase).collect();
    for (i, &c) in lower.iter().enumerate() {
        match fold_char(c) {
            Fold::Keep(k) => word.push(k),
            Fold::Drop => {}
            Fold::Space => flush(&mut word, &mut out),
            Fold::Coord => {
                flush(&mut word, &mut out);
                out.push(Tok::Coord);
            }
            Fold::Hyphen => {
                let spaced =
                    word.is_empty() && lower.get(i + 1).is_none_or(|n| n.is_whitespace()) && i > 0;
                flush(&mut word, &mut out);
                if spaced {
                    out.push(Tok::Coord);
                }
            }
        }
    }
    flush(&mut word, &mut out);
    out
}

fn flush(word: &mut String, out: &mut Vec<Tok>) {
    if word.is_empty() {
        return;
    }
    let w = std::mem::take(word);
    out.push(match w.as_str() {
        "and" | "or" | "و" | "او" => Tok::Coord,
        _ => Tok::Word(stem(&w)),
    });
}

/// One word's stem: the Arabic article dropped, an English plural folded.
pub(crate) fn stem(w: &str) -> String {
    if w.is_ascii() {
        return singular(w);
    }
    strip_article(w).to_string()
}

/// `w` without a leading `ال` (or `لل`), when a word is left.
pub(crate) fn strip_article(w: &str) -> &str {
    let n = w.chars().count();
    for (prefix, least) in [("ال", 4), ("لل", 5)] {
        if n >= least {
            if let Some(rest) = w.strip_prefix(prefix) {
                return rest;
            }
        }
    }
    w
}

/// An English word and its plural as one stem. Not a dictionary: the terms
/// go through it too, so it only has to send both forms to the same place.
fn singular(w: &str) -> String {
    let n = w.len();
    if !w.bytes().all(|b| b.is_ascii_lowercase()) {
        return w.to_string();
    }
    if n >= 4 {
        if let Some(base) = w.strip_suffix("ies") {
            return format!("{base}y");
        }
    }
    if n >= 3 {
        if let Some(base) = w.strip_suffix("ie") {
            return format!("{base}y");
        }
    }
    if n >= 5 {
        for suffix in ["sses", "ches", "shes", "xes", "zzes", "oes"] {
            if w.ends_with(suffix) {
                return w[..n - 2].to_string();
            }
        }
    }
    if n >= 4 && w.ends_with('s') && !w.ends_with("ss") && !w.ends_with("us") && !w.ends_with("is")
    {
        return w[..n - 1].to_string();
    }
    w.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<String> {
        tokens(s)
            .into_iter()
            .map(|t| match t {
                Tok::Word(w) => w,
                Tok::Coord => "&".to_string(),
            })
            .collect()
    }

    #[test]
    fn case_whitespace_and_punctuation() {
        assert_eq!(words("  HOT   Drinks!! "), ["hot", "drink"]);
        // A three-letter word is too short to be read as a plural.
        assert_eq!(words("Add-ons"), ["add", "ons"]);
        assert_eq!(words("Ice-Cream"), ["ice", "cream"]);
        assert_eq!(words("Kid's Meals"), ["kid", "meal"]);
        assert_eq!(words("(New) Coffee."), ["new", "coffee"]);
    }

    #[test]
    fn list_marks_are_kept() {
        assert_eq!(words("Coffee & Tea"), ["coffee", "&", "tea"]);
        assert_eq!(words("Tea and Coffee"), ["tea", "&", "coffee"]);
        assert_eq!(words("Pizza/Pasta"), ["pizza", "&", "pasta"]);
        assert_eq!(words("Burgers - Sandwiches"), ["burger", "&", "sandwich"]);
        assert_eq!(words("بيتزا، باستا"), ["بيتزا", "&", "باستا"]);
        assert_eq!(words("قهوة و شاي"), ["قهوه", "&", "شاي"]);
    }

    #[test]
    fn english_plurals_meet_their_singulars() {
        for (plural, single) in [
            ("juices", "juice"),
            ("sandwiches", "sandwich"),
            ("pastries", "pastry"),
            ("smoothies", "smoothie"),
            ("cookies", "cookie"),
            ("potatoes", "potato"),
            ("boxes", "box"),
            ("dishes", "dish"),
            ("teas", "tea"),
            ("fries", "fries"),
            ("combos", "combo"),
        ] {
            assert_eq!(words(plural), words(single), "{plural}");
        }
        // Not plurals.
        assert_eq!(
            words("hummus glass swiss tea"),
            ["hummus", "glass", "swiss", "tea"]
        );
    }

    #[test]
    fn arabic_forms_fold() {
        assert_eq!(words("قَهْوَة"), ["قهوه"]);
        assert_eq!(words("قهـــوة"), ["قهوه"]);
        assert_eq!(words("القهوة"), ["قهوه"]);
        assert_eq!(words("إضافات"), words("اضافات"));
        assert_eq!(words("آيس كوفى"), ["ايس", "كوفي"]);
        assert_eq!(words("عصائر"), words("عصاير"));
        assert_eq!(words("مياة"), words("مياه"));
        assert_eq!(words("للأطفال"), ["اطفال"]);
        assert_eq!(words("مأكولات بحرية"), ["ماكولات", "بحريه"]);
        // A short word that only looks like it has an article keeps it.
        assert_eq!(words("الو"), ["الو"]);
    }

    #[test]
    fn digits_fold_to_ascii() {
        assert_eq!(words("V٦٠"), ["v60"]);
        assert_eq!(words("قسم ١"), ["قسم", "1"]);
        assert_eq!(words("۷up"), ["7up"]);
    }

    #[test]
    fn accents_fold() {
        assert_eq!(words("Frappé Crêpes Café"), ["frappe", "crepe", "cafe"]);
    }
}
