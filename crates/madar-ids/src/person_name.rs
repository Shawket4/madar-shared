//! A person's name as it is kept, and the key a person is found by.
//!
//! Tellers sign in by name on older tills, and the till's re-sign-in sheet
//! sends the name it shows. A name typed or pasted with a trailing space, two
//! spaces, a no-break space or an invisible direction mark is the same name to
//! everyone who reads it, so it must be the same name to the server, to the
//! sign-in throttle and to a till checking a PIN offline. It used to be
//! compared trimmed on one side and as stored on the other, and a stored
//! `"Ali "` could never sign in (2026-12-12, live).
//!
//! - [`tidy`]: the form a name is STORED in from now on: trimmed, each run of
//!   white space (any Unicode space, the no-break ones included) made one plain
//!   space, invisible marks dropped. Case and letters are kept: names print on
//!   receipts.
//! - [`key`]: the form two names are COMPARED in: [`tidy`], then lower case.
//!   Compare `key(a) == key(b)`, on BOTH sides, everywhere a person is found by
//!   name. Names already stored are never rewritten; the key makes them match.
//!
//! Pinned by `vectors/person_name_vectors.json`.

/// Zero-width and direction marks a name can carry from a paste (WhatsApp,
/// a spreadsheet, an Arabic keyboard) that nobody can see. Dropped. The
/// joiners U+200C and U+200D are NOT here: they shape Arabic and Persian
/// script, so they are part of the name.
fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200B}' // zero width space
            | '\u{200E}' // left-to-right mark
            | '\u{200F}' // right-to-left mark
            | '\u{061C}' // Arabic letter mark
            | '\u{202A}'..='\u{202E}' // direction embeddings and overrides
            | '\u{2060}' // word joiner
            | '\u{2066}'..='\u{2069}' // direction isolates
            | '\u{FEFF}' // byte order mark / zero width no-break space
    )
}

/// The stored form of a name: trimmed, white space runs made one space,
/// invisible marks dropped. Empty when the name is only spaces and marks.
#[must_use]
pub fn tidy(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut gap = false;
    for c in raw.chars() {
        if invisible(c) {
            continue;
        }
        // `char::is_whitespace` is Unicode's White_Space: the ASCII spaces,
        // tabs and line breaks, U+0085, the no-break space U+00A0, U+1680,
        // U+2000..=U+200A, U+2028, U+2029, the narrow no-break U+202F,
        // U+205F and the ideographic space U+3000.
        if c.is_whitespace() {
            gap = !out.is_empty();
            continue;
        }
        if gap {
            out.push(' ');
            gap = false;
        }
        out.push(c);
    }
    out
}

/// The key two names are compared by: [`tidy`], then lower case (Unicode, so
/// `Ä` and `ä` meet; Arabic has no case and is unchanged). Lower case, not a
/// full case fold: `ß` and `ss` stay apart, and `İ` lowers to `i` plus a
/// combining dot, so `"İbrahim"` and `"ibrahim"` do not meet (no NFC step
/// either). Egyptian names are rarely touched by this; typed exactly, they
/// always match.
#[must_use]
pub fn key(raw: &str) -> String {
    tidy(raw).to_lowercase()
}

/// Do two names name the same person (`key(a) == key(b)`)?
#[must_use]
pub fn same(a: &str, b: &str) -> bool {
    key(a) == key(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Vector {
        raw: String,
        tidy: String,
        key: String,
    }

    /// `[{"raw", "tidy", "key"}, …]`
    #[test]
    fn person_name_vectors() {
        let v: Vec<Vector> = serde_json::from_str(crate::vectors::PERSON_NAME).unwrap();
        assert!(v.len() >= 10);
        for case in v {
            assert_eq!(tidy(&case.raw), case.tidy, "tidy {:?}", case.raw);
            assert_eq!(key(&case.raw), case.key, "key {:?}", case.raw);
            // Both are idempotent, and the key of the stored form is the key.
            assert_eq!(tidy(&case.tidy), case.tidy, "tidy twice {:?}", case.raw);
            assert_eq!(key(&case.tidy), case.key, "key of tidy {:?}", case.raw);
        }
    }

    #[test]
    fn the_same_person_however_the_name_was_typed() {
        for typed in [
            "Ali",
            "Ali ",
            " Ali",
            "ali",
            "ALI",
            "Ali\u{00A0}",
            "\tAli\n",
        ] {
            assert!(same("Ali", typed), "{typed:?}");
        }
        assert!(same("Mona  Adel", "mona adel"));
        assert!(same("Mona\u{00A0}Adel", "Mona Adel"));
        assert!(same("محمد  علي ", "محمد علي"));
        assert!(!same("Ali", "Alia"));
        assert!(!same("Mona Adel", "MonaAdel"));
    }
}
