//! The automatic match: a category's name, then its items' names, against
//! the catalogue's terms.
//!
//! **One name** ([`judge`]). The name is folded to words (`normalize`) and
//! read left to right; at each word the longest run of words that is a term
//! is taken (`ice cream` before `ice`, `coffee beans` before `coffee`).
//! Fillers (`fresh`, `our`, `قسم`) and bare numbers are read past. Then:
//!
//! - no term found: the name says nothing;
//! - more words left over than words understood: it says nothing either
//!   (`Tea House Legends Wall`);
//! - the name lists things (`&`, `and`, `و`, `/`, a comma): every kind it
//!   names counts, and two different ones are ambiguous (`Coffee & Tea`);
//! - otherwise the term that tells the most decides, by rank: a named dish
//!   over the way it is served (`Shawarma Sandwiches` is shawarma), a way of
//!   serving over an ingredient or an occasion (`Chicken Sandwiches` is
//!   sandwiches), any of them over a generic word (`Breakfast Meals` is
//!   breakfast). Two kinds at the deciding rank are ambiguous;
//! - a generic word answers only when nothing is left over (`Hot` is the hot
//!   drinks; `Hot Kitchen` says nothing).
//!
//! **A category's names together** ([`match_names`]). Each spelling (the
//! base name, each translation) is judged alone. If any is ambiguous, the
//! category is. Otherwise the spelling that tells the most decides, by the
//! same ranks (`Drinks` / `مشروبات ساخنة` is the hot drinks), and two
//! spellings naming different kinds at that rank are ambiguous.
//!
//! **The items** ([`match_category`]). Only when the names did not settle
//! it. Each item's names are judged as above and an item that names one
//! kind votes for it. When the category's name was ambiguous, only votes
//! for the kinds it named count. A kind wins with a clear majority: at
//! least two votes and at least three fifths of ALL the category's items.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;

use super::kinds::{Kind, FILLERS, GENERIC, KINDS};
use super::normalize::{stem, tokens, Tok};
use super::{Match, MatchedBy};

/// The longest term, in words.
pub(crate) const MAX_TERM_WORDS: usize = 3;

/// The least votes a kind needs from a category's items.
const MIN_VOTES: usize = 2;
/// The share of a category's items a kind needs: 3 in 5.
const MAJORITY: (usize, usize) = (3, 5);

/// What a category's names say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameMatch {
    /// One kind.
    Kind(&'static Kind),
    /// More than one: the kinds, sorted by key.
    Ambiguous(Vec<&'static Kind>),
    /// Nothing the catalogue knows.
    Unknown,
}

struct Index {
    /// A folded term (its words joined by a space) → (kind, rank).
    terms: HashMap<String, (usize, u8)>,
    fillers: HashSet<String>,
    /// Every word of every term, and every filler: what tells a word that
    /// starts with a `و` of its own (`وافل`) from one joined to an "and".
    words: HashSet<String>,
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut terms = HashMap::new();
        let mut words = HashSet::new();
        for (i, kind) in KINDS.iter().enumerate() {
            for term in kind.terms {
                let phrase = plain_words(term.text);
                words.extend(phrase.iter().cloned());
                terms.insert(phrase.join(" "), (i, term.rank));
            }
        }
        let fillers: HashSet<String> = FILLERS.iter().flat_map(|f| plain_words(f)).collect();
        words.extend(fillers.iter().cloned());
        Index {
            terms,
            fillers,
            words,
        }
    })
}

fn plain_words(s: &str) -> Vec<String> {
    tokens(s)
        .into_iter()
        .filter_map(|t| match t {
            Tok::Word(w) => Some(w),
            Tok::Coord => None,
        })
        .collect()
}

/// `toks` with an Arabic "and" written onto the next word split off: a word
/// that starts with `و`, is not itself a known word, and is one without it.
fn split_conjunctions(toks: Vec<Tok>, index: &Index) -> Vec<Tok> {
    let mut out = Vec::with_capacity(toks.len());
    for tok in toks {
        if let Tok::Word(w) = &tok {
            if !index.words.contains(w) {
                if let Some(rest) = w.strip_prefix('و') {
                    let rest = stem(rest);
                    if rest.chars().count() >= 2 && index.words.contains(&rest) {
                        out.push(Tok::Coord);
                        out.push(Tok::Word(rest));
                        continue;
                    }
                }
            }
        }
        out.push(tok);
    }
    out
}

/// What one spelling says.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Judged {
    Unknown,
    /// One kind, and the rank of the term that named it.
    One(usize, u8),
    Many(BTreeSet<usize>),
}

fn judge(name: &str, index: &Index) -> Judged {
    let toks = split_conjunctions(tokens(name), index);
    let mut found: Vec<(usize, u8)> = Vec::new();
    let mut understood = 0usize;
    let mut left_over = 0usize;
    let mut lists = false;
    let mut i = 0;
    while i < toks.len() {
        let Tok::Word(word) = &toks[i] else {
            lists = true;
            i += 1;
            continue;
        };
        // The longest run of words from here that is a term.
        let run = toks[i..]
            .iter()
            .take(MAX_TERM_WORDS)
            .take_while(|t| matches!(t, Tok::Word(_)))
            .count();
        let hit = (1..=run).rev().find_map(|len| {
            let phrase: Vec<&str> = toks[i..i + len]
                .iter()
                .filter_map(|t| match t {
                    Tok::Word(w) => Some(w.as_str()),
                    Tok::Coord => None,
                })
                .collect();
            index.terms.get(&phrase.join(" ")).map(|hit| (len, *hit))
        });
        match hit {
            Some((len, kind)) => {
                found.push(kind);
                understood += len;
                i += len;
            }
            None => {
                let number = word.bytes().all(|b| b.is_ascii_digit());
                if !number && !index.fillers.contains(word) {
                    left_over += 1;
                }
                i += 1;
            }
        }
    }
    if found.is_empty() || left_over > understood {
        return Judged::Unknown;
    }
    let top = found.iter().map(|(_, rank)| *rank).max().unwrap_or(GENERIC);
    let kinds: BTreeSet<usize> = found
        .iter()
        .filter(|(_, rank)| lists || *rank == top)
        .map(|(kind, _)| *kind)
        .collect();
    let mut kinds = kinds.into_iter();
    match (kinds.next(), kinds.next()) {
        (Some(one), None) => {
            // A generic word needs the whole name understood.
            if top == GENERIC && left_over > 0 {
                Judged::Unknown
            } else {
                Judged::One(one, top)
            }
        }
        (Some(a), Some(b)) => Judged::Many([a, b].into_iter().chain(kinds).collect()),
        _ => Judged::Unknown,
    }
}

/// Every spelling judged, then weighed together.
fn judge_all(names: &[&str], index: &Index) -> Judged {
    let judged: Vec<Judged> = names.iter().map(|n| judge(n, index)).collect();
    if judged.iter().any(|j| matches!(j, Judged::Many(_))) {
        // One spelling lists two kinds: so does the category, with every
        // kind any spelling named.
        return Judged::Many(
            judged
                .iter()
                .flat_map(|j| match j {
                    Judged::Many(kinds) => kinds.iter().copied().collect::<Vec<_>>(),
                    Judged::One(kind, _) => vec![*kind],
                    Judged::Unknown => Vec::new(),
                })
                .collect(),
        );
    }
    let ones: Vec<(usize, u8)> = judged
        .iter()
        .filter_map(|j| match j {
            Judged::One(kind, rank) => Some((*kind, *rank)),
            _ => None,
        })
        .collect();
    let Some(top) = ones.iter().map(|(_, rank)| *rank).max() else {
        return Judged::Unknown;
    };
    let kinds: BTreeSet<usize> = ones
        .iter()
        .filter(|(_, rank)| *rank == top)
        .map(|(kind, _)| *kind)
        .collect();
    if kinds.len() == 1 {
        Judged::One(kinds.into_iter().next().unwrap_or_default(), top)
    } else {
        Judged::Many(kinds)
    }
}

/// What a category's names say: every spelling of its name (the base name
/// and its translations, in any order).
pub fn match_names(names: &[&str]) -> NameMatch {
    match judge_all(names, index()) {
        Judged::Unknown => NameMatch::Unknown,
        Judged::One(kind, _) => NameMatch::Kind(&KINDS[kind]),
        Judged::Many(kinds) => {
            let mut kinds: Vec<&'static Kind> = kinds.into_iter().map(|k| &KINDS[k]).collect();
            kinds.sort_by_key(|k| k.key);
            NameMatch::Ambiguous(kinds)
        }
    }
}

/// The kind a category matches: by its names, else by a clear majority of
/// its items (`items`: each active item's spellings).
pub fn match_category(names: &[&str], items: &[&[&str]]) -> Option<Match> {
    let index = index();
    let named = match judge_all(names, index) {
        Judged::One(kind, _) => {
            return Some(Match {
                kind: &KINDS[kind],
                by: MatchedBy::Name,
            })
        }
        // The items may only break the tie between the kinds it named.
        Judged::Many(kinds) => Some(kinds),
        Judged::Unknown => None,
    };
    let mut votes: BTreeMap<usize, usize> = BTreeMap::new();
    for item in items {
        if let Judged::One(kind, _) = judge_all(item, index) {
            if named.as_ref().is_none_or(|kinds| kinds.contains(&kind)) {
                *votes.entry(kind).or_default() += 1;
            }
        }
    }
    // The most votes; a tie at the top cannot reach three fifths twice, so
    // the first of equals never wins by its place.
    let (kind, count) = votes
        .into_iter()
        .max_by_key(|(kind, count)| (*count, usize::MAX - kind))?;
    let (num, den) = MAJORITY;
    (count >= MIN_VOTES && count * den >= items.len() * num).then_some(Match {
        kind: &KINDS[kind],
        by: MatchedBy::Items,
    })
}
