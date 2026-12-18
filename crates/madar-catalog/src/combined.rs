//! Combined categories: a selling shortcut on the POS.
//!
//! A combined category puts several menu categories under one extra entry of
//! the till's category row ("Drinks" for Hot coffee, Iced coffee and Tea). It
//! shows **only on the POS**: the public menu, the ordering pages, the
//! kitchen, receipts and reports never read one, and an item keeps its one
//! real category everywhere. The real categories stay in the row beside it,
//! and a category may sit in more than one combined category.
//!
//! One copy of the rules, run by the server (which builds what a branch's
//! tills are sent), the POS core (the Sell screen) and both dashboards (their
//! lists and the "on the till" preview):
//!
//! - **Which ones a branch sees** ([`listed`], [`for_branch`]): the
//!   organisation's, minus the ones hidden at that branch, plus the branch's
//!   own (`branch_id` set: it exists at that branch only).
//! - **Their order** ([`cmp`]): the organisation's before a branch's own; then
//!   the manager's order (`display_order`, lower first, missing is 0); ties by
//!   the name the reader sees ([`crate::order::resolve_name`]'s rule), compared
//!   by Unicode code point; an equal name by `id`. The category rule
//!   ([`crate::order::cmp`]) with the scope put first.
//! - **Where they stand in the row** ([`row`]): combined categories first,
//!   then the real categories in their own order.
//! - **What one contains** ([`sections`]): its member categories in the
//!   manager's order, each with its items in the order the reader's menu lists
//!   them, under a heading that is the category's name. A member that is
//!   deleted, switched off or unknown to the reader drops out, and so does one
//!   with no item to sell; a category named twice counts once, where it first
//!   stands.
//! - **When it is hidden** ([`shown`]): when nothing is left to sell in it.
//! - **Its picture** ([`picture`]): the manager's pick from the catalogue of
//!   category pictures, else the kind its own name matches
//!   ([`crate::category_image::match_names`]), else the picture of the first
//!   of its shown member categories that has one, else none.
//!
//! The items inside a member category keep the order of the list the reader
//! passes: the menu has no item order rule of its own yet (see
//! [`crate::order`]). A reader that sorts its items by a rule passes them
//! sorted.
//!
//! Pinned by the hand-computed `vectors/combined_category_vectors.json`.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::category_image::{self, NameMatch};
use crate::order::Translations;

/// A combined category as the API sends it (`/combined-categories`, and the
/// list a till's `branch_settings` row carries). Other fields are ignored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(rename = "CombinedCategoryIn")
)]
pub struct Combined {
    pub id: String,
    pub name: String,
    /// `{ "ar": "…", … }`; missing or `null` is none.
    #[serde(default)]
    #[cfg_attr(
        feature = "tsify",
        tsify(type = "Record<string, unknown> | null", optional)
    )]
    pub name_translations: Translations,
    /// Missing or `null`: the whole organisation's. Set: it exists at that
    /// branch only.
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub branch_id: Option<String>,
    /// Missing or `null` is 0.
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub display_order: Option<i32>,
    /// The member categories, in the manager's order.
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub category_ids: Vec<String>,
    /// The branches whose tills do not show this (an organisation's one only).
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub hidden_branch_ids: Vec<String>,
    /// The manager's pick from the catalogue of category pictures, if any.
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub image_catalog_key: Option<String>,
}

/// A menu category as the reader holds it: what the rule reads of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(rename = "CombinedMenuCategory")
)]
pub struct MenuCategory {
    pub id: String,
    pub name: String,
    #[serde(default)]
    #[cfg_attr(
        feature = "tsify",
        tsify(type = "Record<string, unknown> | null", optional)
    )]
    pub name_translations: Translations,
    /// Missing or `null` is on.
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub is_active: Option<bool>,
    /// Set (to anything): the category is deleted.
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub deleted_at: Option<String>,
    /// Whether the reader has a picture for it (missing is no).
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub has_picture: Option<bool>,
}

impl MenuCategory {
    fn live(&self) -> bool {
        self.is_active.unwrap_or(true) && self.deleted_at.is_none()
    }
}

/// A menu item as the reader holds it: what the rule reads of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(rename = "CombinedMenuItem")
)]
pub struct MenuItem {
    pub id: String,
    /// The item's one real category.
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub category_id: Option<String>,
    /// Missing or `null` is on.
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub is_active: Option<bool>,
    /// Whether the reader can sell it where it stands (a branch's or a
    /// channel's availability). Missing or `null` is yes.
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub available: Option<bool>,
    /// Set (to anything): the item is deleted.
    #[serde(default)]
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub deleted_at: Option<String>,
}

impl MenuItem {
    fn sells(&self) -> bool {
        self.is_active.unwrap_or(true)
            && self.available.unwrap_or(true)
            && self.deleted_at.is_none()
    }
}

/// One row of a management list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(rename = "CombinedListed")
)]
pub struct Listed {
    /// The position of the combined category in the list that was passed.
    pub index: usize,
    /// Whether the branch asked about hides it (never for a branch's own, and
    /// never when no branch was named).
    pub hidden: bool,
}

/// What one combined category is ordered by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key<'a> {
    /// Whether it is a branch's own (the organisation's come first).
    pub branch_own: bool,
    pub display_order: i32,
    /// The name the reader sees (already resolved for their locale).
    pub name: &'a str,
    pub id: &'a str,
}

/// The order: the organisation's before a branch's own, then
/// `display_order`, then the name by code point, then `id`.
pub fn cmp(a: &Key<'_>, b: &Key<'_>) -> Ordering {
    a.branch_own
        .cmp(&b.branch_own)
        .then_with(|| a.display_order.cmp(&b.display_order))
        .then_with(|| a.name.cmp(b.name))
        .then_with(|| a.id.cmp(b.id))
}

/// The combined categories a manager lists, in order, for a reader in
/// `locale`.
///
/// - `branch` is `None`: the organisation's own setup, so only the
///   organisation's combined categories.
/// - `branch` is `Some`: that branch's setup, so the organisation's (each
///   flagged when the branch hides it) and then the branch's own. Another
///   branch's own are never listed.
pub fn listed(all: &[Combined], branch: Option<&str>, locale: &str) -> Vec<Listed> {
    let names: Vec<String> = all
        .iter()
        .map(|c| c.name_translations.resolve(&c.name, locale))
        .collect();
    let key = |i: usize| Key {
        branch_own: all[i].branch_id.is_some(),
        display_order: all[i].display_order.unwrap_or(0),
        name: &names[i],
        id: &all[i].id,
    };
    let mut order: Vec<usize> = (0..all.len())
        .filter(|&i| match (&all[i].branch_id, branch) {
            (None, _) => true,
            (Some(own), Some(b)) => own == b,
            (Some(_), None) => false,
        })
        .collect();
    order.sort_by(|&a, &b| cmp(&key(a), &key(b)));
    order
        .into_iter()
        .map(|index| Listed {
            index,
            hidden: all[index].branch_id.is_none()
                && branch.is_some_and(|b| all[index].hidden_branch_ids.iter().any(|h| h == b)),
        })
        .collect()
}

/// The positions of the combined categories a branch's tills are offered, in
/// order: the organisation's that the branch does not hide, then its own.
/// `None` is a branch with no setup of its own: the organisation's, all of
/// them.
pub fn for_branch(all: &[Combined], branch: Option<&str>, locale: &str) -> Vec<usize> {
    listed(all, branch, locale)
        .into_iter()
        .filter(|l| !l.hidden)
        .map(|l| l.index)
        .collect()
}

/// One member category of a combined category as it is laid out: its heading
/// and its items.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(rename = "CombinedSection")
)]
pub struct Section {
    pub category_id: String,
    /// The heading: the category's name as the reader sees it.
    pub name: String,
    /// The items under it, in the order the reader's menu lists them. Never
    /// empty.
    pub item_ids: Vec<String>,
}

/// What a combined category contains for a reader holding `categories` and
/// `items`: one [`Section`] per member category that is live and has
/// something to sell, in the manager's order.
pub fn sections(
    combined: &Combined,
    categories: &[MenuCategory],
    items: &[MenuItem],
    locale: &str,
) -> Vec<Section> {
    let by_id: HashMap<&str, &MenuCategory> =
        categories.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    for member in &combined.category_ids {
        if !seen.insert(member.as_str()) {
            continue;
        }
        let Some(category) = by_id.get(member.as_str()).filter(|c| c.live()) else {
            continue;
        };
        let item_ids: Vec<String> = items
            .iter()
            .filter(|i| i.sells() && i.category_id.as_deref() == Some(member.as_str()))
            .map(|i| i.id.clone())
            .collect();
        if item_ids.is_empty() {
            continue;
        }
        out.push(Section {
            category_id: category.id.clone(),
            name: category.name_translations.resolve(&category.name, locale),
            item_ids,
        });
    }
    out
}

/// Where a combined category's picture comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(rename = "CombinedPictureSource")
)]
pub enum PictureSource {
    /// The manager's pick from the catalogue of category pictures.
    OverrideCatalog,
    /// The catalogue kind its own name matched.
    Matched,
    /// The picture of one of its member categories.
    Category,
    /// No picture.
    None,
}

/// A combined category's picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(rename = "CombinedPicture")
)]
pub struct Picture {
    #[cfg_attr(feature = "tsify", tsify(type = "CombinedPictureSource"))]
    pub source: PictureSource,
    /// The catalogue kind to draw (`override_catalog`, `matched`).
    pub catalog_key: Option<String>,
    /// The member category whose picture this is (`category`).
    pub category_id: Option<String>,
}

/// The picture of a combined category laid out as `sections`: the manager's
/// pick (a key this catalogue does not hold is no pick), else the kind its
/// own name says (every spelling of it; a name that says two kinds says
/// none), else the first shown member category that has a picture, else none.
pub fn picture(combined: &Combined, categories: &[MenuCategory], sections: &[Section]) -> Picture {
    let of = |source, catalog_key: Option<&str>, category_id: Option<&str>| Picture {
        source,
        catalog_key: catalog_key.map(str::to_string),
        category_id: category_id.map(str::to_string),
    };
    if let Some(kind) = combined
        .image_catalog_key
        .as_deref()
        .and_then(category_image::kind)
    {
        return of(PictureSource::OverrideCatalog, Some(kind.key), None);
    }
    let mut names: Vec<&str> = vec![combined.name.as_str()];
    names.extend(combined.name_translations.0.values().map(String::as_str));
    if let NameMatch::Kind(kind) = category_image::match_names(&names) {
        return of(PictureSource::Matched, Some(kind.key), None);
    }
    let pictured: HashSet<&str> = categories
        .iter()
        .filter(|c| c.has_picture.unwrap_or(false))
        .map(|c| c.id.as_str())
        .collect();
    match sections
        .iter()
        .find(|s| pictured.contains(s.category_id.as_str()))
    {
        Some(s) => of(PictureSource::Category, None, Some(&s.category_id)),
        None => of(PictureSource::None, None, None),
    }
}

/// A combined category as a till shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(rename = "CombinedShown")
)]
pub struct Shown {
    pub id: String,
    /// Its name as the reader sees it.
    pub name: String,
    /// What it opens: never empty.
    #[cfg_attr(feature = "tsify", tsify(type = "CombinedSection[]"))]
    pub sections: Vec<Section>,
    #[cfg_attr(feature = "tsify", tsify(type = "CombinedPicture"))]
    pub picture: Picture,
}

/// The combined categories a till of `branch` shows a reader in `locale`
/// who holds `categories` and `items`, in order: [`for_branch`]'s, each laid
/// out by [`sections`], the ones with nothing to sell left out.
pub fn shown(
    all: &[Combined],
    branch: Option<&str>,
    categories: &[MenuCategory],
    items: &[MenuItem],
    locale: &str,
) -> Vec<Shown> {
    for_branch(all, branch, locale)
        .into_iter()
        .filter_map(|i| {
            let c = &all[i];
            let sections = sections(c, categories, items, locale);
            if sections.is_empty() {
                return None;
            }
            Some(Shown {
                id: c.id.clone(),
                name: c.name_translations.resolve(&c.name, locale),
                picture: picture(c, categories, &sections),
                sections,
            })
        })
        .collect()
}

/// What an entry of the till's category row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(rename = "CategoryRowKind")
)]
pub enum EntryKind {
    Combined,
    Category,
}

/// One entry of the till's category row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "tsify",
    derive(tsify::Tsify),
    tsify(rename = "CategoryRowEntry")
)]
pub struct Entry {
    #[cfg_attr(feature = "tsify", tsify(type = "CategoryRowKind"))]
    pub kind: EntryKind,
    pub id: String,
}

/// The till's category row: the shown combined categories first, in their
/// order, then every real category, in the order given (the menu's:
/// [`crate::order`]). A combined category never takes a real one out of the
/// row.
pub fn row(shown: &[Shown], category_ids: &[String]) -> Vec<Entry> {
    shown
        .iter()
        .map(|s| Entry {
            kind: EntryKind::Combined,
            id: s.id.clone(),
        })
        .chain(category_ids.iter().map(|id| Entry {
            kind: EntryKind::Category,
            id: id.clone(),
        }))
        .collect()
}

/// The shape of `combined_category_vectors.json`, and each case run.
pub mod vectors {
    use super::*;

    #[derive(Clone, Debug, Deserialize)]
    pub struct Vectors {
        pub about: String,
        pub listed: Vec<ListedCase>,
        pub shown: Vec<ShownCase>,
        pub row: Vec<RowCase>,
    }

    /// [`listed`]: which ones a manager lists, in order, and which the
    /// branch hides.
    #[derive(Clone, Debug, Deserialize)]
    pub struct ListedCase {
        pub name: String,
        pub locale: String,
        #[serde(default)]
        pub branch: Option<String>,
        pub combined: Vec<Combined>,
        /// `[id, hidden]`, in the order listed.
        pub expected: Vec<(String, bool)>,
    }

    /// [`shown`]: what a till shows.
    #[derive(Clone, Debug, Deserialize)]
    pub struct ShownCase {
        pub name: String,
        pub locale: String,
        #[serde(default)]
        pub branch: Option<String>,
        pub combined: Vec<Combined>,
        pub categories: Vec<MenuCategory>,
        pub items: Vec<MenuItem>,
        pub expected: Vec<Shown>,
    }

    /// [`row`]: the till's category row.
    #[derive(Clone, Debug, Deserialize)]
    pub struct RowCase {
        pub name: String,
        /// The shown combined categories' ids.
        pub combined: Vec<String>,
        /// The real categories, in the menu's order.
        pub categories: Vec<String>,
        /// `[kind, id]`.
        pub expected: Vec<(EntryKind, String)>,
    }

    impl Vectors {
        pub fn load() -> Self {
            serde_json::from_str(crate::vectors::COMBINED_CATEGORY)
                .expect("combined_category_vectors.json parses")
        }
    }

    pub fn run_listed(case: &ListedCase) -> Vec<(String, bool)> {
        listed(&case.combined, case.branch.as_deref(), &case.locale)
            .into_iter()
            .map(|l| (case.combined[l.index].id.clone(), l.hidden))
            .collect()
    }

    pub fn run_shown(case: &ShownCase) -> Vec<Shown> {
        shown(
            &case.combined,
            case.branch.as_deref(),
            &case.categories,
            &case.items,
            &case.locale,
        )
    }

    pub fn run_row(case: &RowCase) -> Vec<(EntryKind, String)> {
        let shown: Vec<Shown> = case
            .combined
            .iter()
            .map(|id| Shown {
                id: id.clone(),
                name: String::new(),
                sections: Vec::new(),
                picture: Picture {
                    source: PictureSource::None,
                    catalog_key: None,
                    category_id: None,
                },
            })
            .collect();
        row(&shown, &case.categories)
            .into_iter()
            .map(|e| (e.kind, e.id))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::vectors::*;
    use super::*;

    #[test]
    fn every_listed_case() {
        let v = Vectors::load();
        assert!(v.listed.len() >= 8, "{} cases", v.listed.len());
        for c in &v.listed {
            assert_eq!(run_listed(c), c.expected, "{}", c.name);
        }
    }

    #[test]
    fn every_shown_case() {
        let v = Vectors::load();
        assert!(v.shown.len() >= 12, "{} cases", v.shown.len());
        for c in &v.shown {
            assert_eq!(run_shown(c), c.expected, "{}", c.name);
        }
    }

    #[test]
    fn every_row_case() {
        let v = Vectors::load();
        assert!(v.row.len() >= 3, "{} cases", v.row.len());
        for c in &v.row {
            assert_eq!(run_row(c), c.expected, "{}", c.name);
        }
    }

    #[test]
    fn the_order_does_not_depend_on_the_input_order() {
        for c in &Vectors::load().listed {
            let mut reversed = c.clone();
            reversed.combined.reverse();
            assert_eq!(run_listed(&reversed), c.expected, "{} (reversed)", c.name);
        }
        for c in &Vectors::load().shown {
            // The combined categories' and the categories' order say nothing;
            // the items' order is the menu's and is kept.
            let mut reversed = c.clone();
            reversed.combined.reverse();
            reversed.categories.reverse();
            assert_eq!(run_shown(&reversed), c.expected, "{} (reversed)", c.name);
        }
    }

    #[test]
    fn a_branch_is_offered_what_it_lists_and_does_not_hide() {
        for c in &Vectors::load().listed {
            let offered: Vec<String> = for_branch(&c.combined, c.branch.as_deref(), &c.locale)
                .into_iter()
                .map(|i| c.combined[i].id.clone())
                .collect();
            let expected: Vec<String> = c
                .expected
                .iter()
                .filter(|(_, hidden)| !hidden)
                .map(|(id, _)| id.clone())
                .collect();
            assert_eq!(offered, expected, "{}", c.name);
        }
    }

    #[test]
    fn what_a_till_was_sent_shows_the_same_when_asked_again() {
        // The server sends a branch its own list ([`for_branch`]); the till
        // runs [`shown`] over that list for the same branch. Same answer as
        // over the whole organisation's list.
        for c in &Vectors::load().shown {
            let sent: Vec<Combined> = for_branch(&c.combined, c.branch.as_deref(), &c.locale)
                .into_iter()
                .map(|i| Combined {
                    hidden_branch_ids: Vec::new(),
                    ..c.combined[i].clone()
                })
                .collect();
            assert_eq!(
                shown(
                    &sent,
                    c.branch.as_deref(),
                    &c.categories,
                    &c.items,
                    &c.locale
                ),
                c.expected,
                "{}",
                c.name
            );
        }
    }

    #[test]
    fn nothing_shown_is_ever_empty() {
        for c in &Vectors::load().shown {
            for s in run_shown(c) {
                assert!(!s.sections.is_empty(), "{}: {}", c.name, s.id);
                for section in &s.sections {
                    assert!(!section.item_ids.is_empty(), "{}: {}", c.name, s.id);
                }
            }
        }
    }

    #[test]
    fn the_wire_types_read_what_the_api_sends() {
        // Missing and null fields are the defaults; other fields are ignored.
        let c: Combined = serde_json::from_str(
            r#"{"id":"k","name":"Drinks","name_translations":null,"branch_id":null,
                "display_order":null,"org_id":"o","created_at":"2026-12-04T00:00:00Z"}"#,
        )
        .unwrap();
        assert_eq!(
            c,
            Combined {
                id: "k".into(),
                name: "Drinks".into(),
                ..Combined::default()
            }
        );
        let cat: MenuCategory = serde_json::from_str(r#"{"id":"c","name":"Tea"}"#).unwrap();
        assert!(cat.live());
        let off: MenuCategory =
            serde_json::from_str(r#"{"id":"c","name":"Tea","is_active":false}"#).unwrap();
        assert!(!off.live());
        let gone: MenuCategory =
            serde_json::from_str(r#"{"id":"c","name":"Tea","deleted_at":"2026-12-04T00:00:00Z"}"#)
                .unwrap();
        assert!(!gone.live());
        let item: MenuItem = serde_json::from_str(r#"{"id":"i","category_id":"c"}"#).unwrap();
        assert!(item.sells());
        let unavailable: MenuItem =
            serde_json::from_str(r#"{"id":"i","category_id":"c","available":false}"#).unwrap();
        assert!(!unavailable.sells());
    }

    #[test]
    fn an_empty_setup_is_an_empty_row_of_real_categories() {
        assert!(listed(&[], Some("b"), "en").is_empty());
        assert!(shown(&[], None, &[], &[], "en").is_empty());
        assert_eq!(
            row(&[], &["a".to_string()]),
            vec![Entry {
                kind: EntryKind::Category,
                id: "a".into()
            }]
        );
    }
}
