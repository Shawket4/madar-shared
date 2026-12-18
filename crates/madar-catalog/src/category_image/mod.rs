//! A menu category's picture: which one a category gets, and why.
//!
//! Every category resolves to one picture, in this order ([`resolve`]):
//!
//! 1. **The shop's catalogue pick** ([`Source::OverrideCatalog`]): the
//!    category is pinned to a [`Kind`] of the built-in catalogue.
//! 2. **The shop's own upload** ([`Source::OverrideUpload`]).
//! 3. **The automatic match** ([`Source::Matched`], [`match_category`]): the
//!    category's name, in every language it has, read against the
//!    catalogue's terms; when the name says nothing, or names more than one
//!    kind, the names of its items get a say, with a clear majority only.
//! 4. **An item's picture** ([`Source::Item`]): the first of the category's
//!    items, by base name then id, that has one.
//! 5. **Nothing** ([`Source::None`]).
//!
//! A wrong picture is worse than none, so the match prefers saying nothing:
//! terms match whole words only (`Tea` is not in `Steak`), a name that lists
//! two kinds (`Coffee & Tea`) is ambiguous, and a generic word (`Hot`,
//! `Drinks`) only answers when the rest of the name is understood.
//!
//! - [`kinds`]: the catalogue ([`KINDS`], [`CATALOG_VERSION`]) and its
//!   pictures ([`art`], [`art_fingerprint`]).
//! - [`match_names`], [`match_category`]: the two gates of the match.
//! - [`resolve`]: the whole order, over what a caller knows of one category.
//!
//! The backend runs [`resolve`] for every category it serves; the till shows
//! what the backend resolved and draws the catalogue's pictures from
//! [`art`], compiled into its core at the same tag. No network, no model.
//!
//! Pinned by the hand-written `vectors/category_image_vectors.json`
//! ([`crate::vectors::CATEGORY_IMAGE`]).

pub mod kinds;
mod matcher;
mod normalize;

use serde::{Deserialize, Serialize};

pub use kinds::{kind, Kind, Term, CATALOG_VERSION, DISH, FORMAT, GENERIC, KINDS, TRAIT};
pub use matcher::{match_category, match_names, NameMatch};

/// Where a category's picture comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The shop's own upload.
    OverrideUpload,
    /// The shop pinned the category to a catalogue kind.
    OverrideCatalog,
    /// The catalogue kind the category's name (or its items) matched.
    Matched,
    /// The picture of one of the category's items.
    Item,
    /// No picture.
    None,
}

impl Source {
    /// The wire name (`override_upload`, `override_catalog`, `matched`,
    /// `item`, `none`).
    pub fn as_str(self) -> &'static str {
        match self {
            Source::OverrideUpload => "override_upload",
            Source::OverrideCatalog => "override_catalog",
            Source::Matched => "matched",
            Source::Item => "item",
            Source::None => "none",
        }
    }
}

/// Which gate of the automatic match answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchedBy {
    /// The category's own name.
    Name,
    /// A clear majority of its items' names.
    Items,
}

impl MatchedBy {
    /// The wire name (`name`, `items`).
    pub fn as_str(self) -> &'static str {
        match self {
            MatchedBy::Name => "name",
            MatchedBy::Items => "items",
        }
    }
}

/// What the automatic match answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    pub kind: &'static Kind,
    pub by: MatchedBy,
}

/// One of a category's active items, as [`resolve`] reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item<'a> {
    pub id: &'a str,
    /// Every spelling of its name: the base name FIRST (the fallback's
    /// order is by it), then its translations.
    #[serde(borrow)]
    pub names: Vec<&'a str>,
    /// Whether the item has a picture of its own.
    pub has_image: bool,
}

/// What [`resolve`] reads of one category.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Input<'a> {
    /// The catalogue key the shop pinned the category to, if any.
    #[serde(borrow, default)]
    pub override_key: Option<&'a str>,
    /// Whether the category has a picture the shop uploaded.
    #[serde(default)]
    pub has_upload: bool,
    /// Every spelling of the category's name: the base name and its
    /// translations, in any order.
    #[serde(borrow, default)]
    pub names: Vec<&'a str>,
    /// The category's ACTIVE items, in any order.
    #[serde(borrow, default)]
    pub items: Vec<Item<'a>>,
}

/// A category's resolved picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Resolved<'a> {
    pub source: Source,
    /// The catalogue kind ([`Source::OverrideCatalog`], [`Source::Matched`]).
    #[serde(
        rename = "key",
        serialize_with = "kind_key",
        skip_serializing_if = "Option::is_none"
    )]
    pub kind: Option<&'static Kind>,
    /// Which gate matched ([`Source::Matched`] only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_by: Option<MatchedBy>,
    /// Whose picture ([`Source::Item`] only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<&'a str>,
}

fn kind_key<S: serde::Serializer>(k: &Option<&'static Kind>, s: S) -> Result<S::Ok, S::Error> {
    match k {
        Some(k) => s.serialize_str(k.key),
        None => s.serialize_none(),
    }
}

impl Resolved<'_> {
    const fn of(source: Source) -> Self {
        Resolved {
            source,
            kind: None,
            matched_by: None,
            item_id: None,
        }
    }
}

/// The picture of one category: the shop's catalogue pick, its upload, the
/// automatic match, the first item with a picture, nothing.
///
/// A catalogue key this catalogue does not hold (a kind retired since, or
/// one a newer catalogue added) is no pick: the order goes on.
pub fn resolve<'a>(input: &Input<'a>) -> Resolved<'a> {
    if let Some(kind) = input.override_key.and_then(kind) {
        return Resolved {
            kind: Some(kind),
            ..Resolved::of(Source::OverrideCatalog)
        };
    }
    if input.has_upload {
        return Resolved::of(Source::OverrideUpload);
    }
    let items: Vec<&[&str]> = input.items.iter().map(|i| i.names.as_slice()).collect();
    if let Some(m) = match_category(&input.names, &items) {
        return Resolved {
            kind: Some(m.kind),
            matched_by: Some(m.by),
            ..Resolved::of(Source::Matched)
        };
    }
    match fallback_item(&input.items) {
        Some(item) => Resolved {
            item_id: Some(item.id),
            ..Resolved::of(Source::Item)
        },
        None => Resolved::of(Source::None),
    }
}

/// The item whose picture stands for the category: the first that has one,
/// by base name (Unicode code points, as the menu lists items), then by id.
/// It moves only when the items do.
pub fn fallback_item<'i, 'a>(items: &'i [Item<'a>]) -> Option<&'i Item<'a>> {
    items
        .iter()
        .filter(|i| i.has_image)
        .min_by(|a, b| base_name(a).cmp(base_name(b)).then_with(|| a.id.cmp(b.id)))
}

fn base_name<'a>(item: &Item<'a>) -> &'a str {
    item.names.first().copied().unwrap_or("")
}

/// The picture of the kind `key`, as SVG text.
pub fn art(key: &str) -> Option<&'static str> {
    kind(key).map(|k| k.art)
}

/// A fingerprint of a kind's picture (16 hex digits, FNV-1a over its
/// bytes): it rides in the picture's address, so a redrawn picture is a new
/// address and the old one may be cached for good.
pub fn art_fingerprint(key: &str) -> Option<String> {
    art(key).map(|svg| format!("{:016x}", fnv1a(svg.as_bytes())))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// `category_image_vectors.json`, as the tests of every consumer read it.
pub mod vectors {
    use serde::Deserialize;

    use super::{match_category, match_names, resolve, Input, NameMatch};

    /// The vector file.
    #[derive(Clone, Debug, Deserialize)]
    pub struct Vectors {
        pub about: String,
        pub catalog_version: u32,
        pub names: Vec<NameCase>,
        pub categories: Vec<CategoryCase>,
        pub resolve: Vec<ResolveCase>,
    }

    /// One name-gate case.
    #[derive(Clone, Debug, Deserialize)]
    pub struct NameCase {
        pub name: String,
        #[serde(default)]
        pub why: Option<String>,
        pub names: Vec<String>,
        /// The catalogue key, or none.
        pub expect: Option<String>,
        /// When the name named more than one kind: their keys, sorted.
        #[serde(default)]
        pub ambiguous: Option<Vec<String>>,
    }

    /// One contents-gate case.
    #[derive(Clone, Debug, Deserialize)]
    pub struct CategoryCase {
        pub name: String,
        #[serde(default)]
        pub why: Option<String>,
        pub names: Vec<String>,
        /// Each item's spellings.
        pub items: Vec<Vec<String>>,
        pub expect: Option<ExpectedMatch>,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
    pub struct ExpectedMatch {
        pub key: String,
        /// `name` | `items`.
        pub by: String,
    }

    /// One resolution-order case. `input` is an [`Input`], `expect` a
    /// [`super::Resolved`], both as JSON.
    #[derive(Clone, Debug, Deserialize)]
    pub struct ResolveCase {
        pub name: String,
        #[serde(default)]
        pub why: Option<String>,
        pub input: serde_json::Value,
        pub expect: serde_json::Value,
    }

    impl Vectors {
        pub fn load() -> Self {
            serde_json::from_str(crate::vectors::CATEGORY_IMAGE)
                .expect("category_image_vectors.json parses")
        }
    }

    /// What the name gate answers for `case`: the key, and the ambiguous
    /// kinds when there are any.
    pub fn run_name(case: &NameCase) -> (Option<String>, Option<Vec<String>>) {
        let names: Vec<&str> = case.names.iter().map(String::as_str).collect();
        match match_names(&names) {
            NameMatch::Kind(k) => (Some(k.key.to_string()), None),
            NameMatch::Ambiguous(kinds) => (
                None,
                Some(kinds.iter().map(|k| k.key.to_string()).collect()),
            ),
            NameMatch::Unknown => (None, None),
        }
    }

    /// What the two gates answer for `case`.
    pub fn run_category(case: &CategoryCase) -> Option<ExpectedMatch> {
        let names: Vec<&str> = case.names.iter().map(String::as_str).collect();
        let items: Vec<Vec<&str>> = case
            .items
            .iter()
            .map(|i| i.iter().map(String::as_str).collect())
            .collect();
        let items: Vec<&[&str]> = items.iter().map(Vec::as_slice).collect();
        match_category(&names, &items).map(|m| ExpectedMatch {
            key: m.kind.key.to_string(),
            by: m.by.as_str().to_string(),
        })
    }

    /// What [`resolve`] answers for `case`, as JSON.
    pub fn run_resolve(case: &ResolveCase) -> serde_json::Value {
        let input: Input<'_> =
            Input::deserialize(&case.input).expect("a resolve case's input is an Input");
        serde_json::to_value(resolve(&input)).expect("a Resolved is JSON")
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::normalize::{tokens, Tok};
    use super::vectors::{run_category, run_name, run_resolve, Vectors};
    use super::*;

    #[test]
    fn every_name_case_answers_as_written() {
        let v = Vectors::load();
        assert!(v.names.len() >= 200, "{} name cases", v.names.len());
        let mut bad = Vec::new();
        for case in &v.names {
            let got = run_name(case);
            let want = (case.expect.clone(), case.ambiguous.clone());
            if got != want {
                bad.push(format!(
                    "{}: {:?} → {got:?}, want {want:?}",
                    case.name, case.names
                ));
            }
        }
        assert!(bad.is_empty(), "{} wrong:\n{}", bad.len(), bad.join("\n"));
    }

    #[test]
    fn every_contents_case_answers_as_written() {
        let v = Vectors::load();
        assert!(v.categories.len() >= 12);
        for case in &v.categories {
            assert_eq!(run_category(case), case.expect, "{}", case.name);
        }
    }

    #[test]
    fn every_resolve_case_answers_as_written() {
        let v = Vectors::load();
        assert!(v.resolve.len() >= 12);
        for case in &v.resolve {
            assert_eq!(run_resolve(case), case.expect, "{}", case.name);
        }
    }

    #[test]
    fn the_vectors_cover_both_languages_and_every_outcome() {
        let v = Vectors::load();
        assert_eq!(v.catalog_version, CATALOG_VERSION);
        let arabic = |s: &String| s.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c));
        let positive = v.names.iter().filter(|c| c.expect.is_some());
        let negative = v
            .names
            .iter()
            .filter(|c| c.expect.is_none() && c.ambiguous.is_none());
        let ambiguous = v.names.iter().filter(|c| c.ambiguous.is_some());
        for (what, cases, least) in [
            ("positive", positive.collect::<Vec<_>>(), 150),
            ("negative", negative.collect::<Vec<_>>(), 20),
            ("ambiguous", ambiguous.collect::<Vec<_>>(), 15),
        ] {
            assert!(cases.len() >= least, "{what}: {}", cases.len());
            assert!(
                cases.iter().any(|c| c.names.iter().any(arabic)),
                "{what}: no Arabic case"
            );
            assert!(
                cases
                    .iter()
                    .any(|c| c.names.iter().any(|n| !arabic(n) && !n.is_empty())),
                "{what}: no English case"
            );
        }
        // Every kind is reached by at least one case.
        let reached: BTreeSet<&str> = v.names.iter().filter_map(|c| c.expect.as_deref()).collect();
        let missing: Vec<&str> = KINDS
            .iter()
            .map(|k| k.key)
            .filter(|k| !reached.contains(k))
            .collect();
        assert!(missing.is_empty(), "no case reaches {missing:?}");
    }

    #[test]
    fn keys_are_unique_snake_case_and_named_in_both_languages() {
        let mut seen = BTreeSet::new();
        assert!((40..=60).contains(&KINDS.len()), "{} kinds", KINDS.len());
        for k in KINDS {
            assert!(seen.insert(k.key), "{} twice", k.key);
            assert!(k.key.len() <= 40, "{}", k.key);
            assert!(
                k.key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
                "{}",
                k.key
            );
            assert!(
                !k.name_en.trim().is_empty() && !k.name_ar.trim().is_empty(),
                "{}",
                k.key
            );
            assert!(
                k.name_ar
                    .chars()
                    .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)),
                "{}: the Arabic name is not Arabic",
                k.key
            );
            assert!(!k.terms.is_empty(), "{}", k.key);
        }
    }

    #[test]
    fn a_kinds_own_names_match_it() {
        for k in KINDS {
            for name in [k.name_en, k.name_ar] {
                assert_eq!(
                    match_names(&[name]),
                    NameMatch::Kind(k),
                    "{}: its name {name:?}",
                    k.key
                );
            }
            assert_eq!(
                match_names(&[k.name_en, k.name_ar]),
                NameMatch::Kind(k),
                "{}",
                k.key
            );
        }
    }

    #[test]
    fn no_term_is_shared_or_repeated_and_none_is_a_list_or_a_filler() {
        let fillers: BTreeSet<String> = kinds::FILLERS
            .iter()
            .flat_map(|f| tokens(f))
            .filter_map(|t| match t {
                Tok::Word(w) => Some(w),
                Tok::Coord => None,
            })
            .collect();
        let mut owner: BTreeMap<String, &str> = BTreeMap::new();
        for k in KINDS {
            for t in k.terms {
                assert!(
                    [DISH, FORMAT, TRAIT, GENERIC].contains(&t.rank),
                    "{}: {:?} has no rank",
                    k.key,
                    t.text
                );
                let toks = tokens(t.text);
                let words: Vec<String> = toks
                    .iter()
                    .map(|tok| match tok {
                        Tok::Word(w) => w.clone(),
                        Tok::Coord => panic!("{}: the term {:?} is a list", k.key, t.text),
                    })
                    .collect();
                assert!(!words.is_empty(), "{}: empty term {:?}", k.key, t.text);
                assert!(
                    words.len() <= matcher::MAX_TERM_WORDS,
                    "{}: {:?}",
                    k.key,
                    t.text
                );
                if let [one] = words.as_slice() {
                    assert!(
                        !fillers.contains(one),
                        "{}: {:?} is a filler",
                        k.key,
                        t.text
                    );
                }
                let phrase = words.join(" ");
                if let Some(other) = owner.insert(phrase.clone(), k.key) {
                    panic!(
                        "{:?} ({phrase:?}) is a term of {other} and of {}",
                        t.text, k.key
                    );
                }
            }
        }
    }

    #[test]
    fn whole_words_only() {
        // The brief's example, and its relatives.
        for name in [
            "Steak House",
            "Steakhouse",
            "Team",
            "Teapot",
            "Instead",
            "Coffeeshop",
        ] {
            let m = match_names(&[name]);
            assert!(
                !matches!(m, NameMatch::Kind(k) if k.key == "tea" || k.key == "coffee"),
                "{name}: {m:?}"
            );
        }
    }

    #[test]
    fn matching_is_deterministic_and_order_free() {
        let a = match_names(&["Hot Drinks", "مشروبات ساخنة", "Drinks"]);
        let b = match_names(&["Drinks", "مشروبات ساخنة", "Hot Drinks"]);
        assert_eq!(a, b);
        let items: [&[&str]; 4] = [&["Latte"], &["Espresso"], &["Mocha"], &["Tea"]];
        let mut rev = items;
        rev.reverse();
        assert_eq!(
            match_category(&["Specials"], &items),
            match_category(&["Specials"], &rev)
        );
    }

    #[test]
    fn every_kind_has_a_picture_of_the_set() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("art/category");
        let mut files: BTreeSet<String> = std::fs::read_dir(&dir)
            .expect("art/category exists")
            .map(|e| {
                e.expect("a directory entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|f| f.ends_with(".svg"))
            .collect();
        let mut total = 0;
        let mut seen = BTreeMap::new();
        for k in KINDS {
            assert!(
                files.remove(&format!("{}.svg", k.key)),
                "{}: no file",
                k.key
            );
            let svg = k.art;
            total += svg.len();
            assert!(svg.len() <= 2048, "{}: {} bytes", k.key, svg.len());
            assert!(
                svg.starts_with(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 48 48\" fill=\"none\" \
                     stroke=\"#101820\" stroke-width=\"2.5\" stroke-linecap=\"round\" \
                     stroke-linejoin=\"round\">"
                ),
                "{}: not the set's frame",
                k.key
            );
            assert!(svg.trim_end().ends_with("</svg>"), "{}", k.key);
            // One ink, nothing fetched, nothing scripted, no text to localise.
            for banned in [
                "<image",
                "<script",
                "href",
                "<text",
                "<style",
                "url(",
                "<foreignObject",
            ] {
                assert!(!svg.contains(banned), "{}: {banned}", k.key);
            }
            let colours: BTreeSet<&str> = svg
                .match_indices('#')
                .map(|(i, _)| &svg[i..(i + 7).min(svg.len())])
                .collect();
            assert_eq!(colours, BTreeSet::from(["#101820"]), "{}", k.key);
            if let Some(other) = seen.insert(svg, k.key) {
                panic!("{} and {other} share a picture", k.key);
            }
            assert_eq!(art(k.key), Some(svg));
            assert_eq!(art_fingerprint(k.key).map(|f| f.len()), Some(16));
        }
        assert!(files.is_empty(), "files with no kind: {files:?}");
        assert!(total <= 64 * 1024, "the set is {total} bytes");
        assert_eq!(art("unicorn"), None);
    }

    #[test]
    fn the_fingerprint_is_fnv1a() {
        // The published FNV-1a 64 test values.
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn the_fallback_item_is_stable() {
        let items = vec![
            Item {
                id: "3",
                names: vec!["Sunrise"],
                has_image: true,
            },
            Item {
                id: "2",
                names: vec!["Dune"],
                has_image: false,
            },
            Item {
                id: "1",
                names: vec!["Midnight", "منتصف الليل"],
                has_image: true,
            },
        ];
        assert_eq!(fallback_item(&items).map(|i| i.id), Some("1"));
        let mut rev = items.clone();
        rev.reverse();
        assert_eq!(fallback_item(&rev).map(|i| i.id), Some("1"));
        assert_eq!(fallback_item(&items[1..2]).map(|i| i.id), None);
    }
}
