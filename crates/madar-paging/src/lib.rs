//! # madar-paging
//!
//! How a paged list pages, in ONE copy the web dashboard (through madar-web)
//! and the Flutter dashboard (through its bridge) both run, so the two never
//! disagree on a page count, a numbered window or what a typed page means.
//! The rule (owner, 2026-12-04):
//!
//! - **Rows per page** are one of [`SIZES`] (10, 25, 50, 100, 200), the same
//!   on every list; [`DEFAULT_SIZE`] is 25. [`normalize_size`] turns a stored
//!   or requested size into an allowed one: anything that is not one of the
//!   five is the default.
//! - **Pages are 1-based.** [`page_count`] is `ceil(total / size)`, and an
//!   empty list is one (empty) page. [`clamp_page`] holds a page inside
//!   `1..=page_count`: a page past the end (rows were deleted, a filter
//!   narrowed the list, an old link) is the last page, a page below 1 is 1.
//! - **Changing the size keeps the first visible row on screen**
//!   ([`page_after_resize`]): the new page is the one that holds the row the
//!   old page started with.
//! - **The numbered window** ([`window`]) is the first page, the last page and
//!   the pages around the current one, with a gap where pages are left out.
//!   It never uses more than `slots` cells (a gap is a cell), never fewer
//!   than 5, and a gap always stands for at least two pages.
//! - **The range label** ([`View::from`], [`View::to`], [`View::total`]) is
//!   "26–50 of 1,240"; an empty list is 0–0 of 0.
//! - **An unknown total** pages by what is known. Either the list pages by
//!   limit and offset and counts nothing (the rows up to the end of this page
//!   are known, and whether more follow), or it holds the rows loaded so far
//!   and more exist on the server. The label has no "of"; while more rows
//!   exist the window covers the known pages and the one after them, then
//!   ends in a gap, and "go to page" reaches that page at most.
//! - **"Go to page"** ([`go_to`]): a whole number is clamped into range (`0`
//!   is page 1, a number past the end is the last page); anything else (empty,
//!   words, a sign, a decimal point) is rejected and the list stays where it
//!   is. ASCII, Arabic-Indic and Eastern Arabic-Indic digits all read.
//!
//! - **An export is every row matching the filters**: the page on screen and
//!   the rows-per-page choice never apply to it. One at or above
//!   [`LARGE_EXPORT_ROWS`] ([`is_large_export`]) is large: the dashboards ask
//!   before starting it (and suggest narrowing the filters), and never refuse.
//!
//! Presentation (widgets, strings, where wide becomes narrow) is each
//! dashboard's. Nothing here does I/O; every function is total: no input
//! panics.

use serde::{Deserialize, Serialize};

pub mod vectors;

/// The rows-per-page choices, the same on every list.
pub const SIZES: [u32; 5] = [10, 25, 50, 100, 200];

/// The rows per page of a list nobody has chosen a size for.
pub const DEFAULT_SIZE: u32 = 25;

/// The fewest cells a numbered window is drawn with: first, gap, current,
/// gap, last.
pub const MIN_SLOTS: u32 = 5;

/// The row count from which an export is large: the dashboards confirm before
/// starting it and suggest narrowing the filters; the person may always go
/// ahead. Chosen from a measurement (2026-12-04, the web dashboard against a
/// local backend, no network): the slowest lists to export (orders; tills,
/// read 200 rows a request) take about 0.6 to 1 second per 1,000 rows, so
/// 5,000 rows is where an export starts to take more than a few seconds
/// (10,000 took 6 to 10 seconds). A choice the owner may change: this one
/// number, and the vectors that pin it.
pub const LARGE_EXPORT_ROWS: u64 = 5_000;

/// Whether an export of `rows` rows is large ([`LARGE_EXPORT_ROWS`] or more).
#[must_use]
pub fn is_large_export(rows: u64) -> bool {
    rows >= LARGE_EXPORT_ROWS
}

/// A stored or requested size as an allowed one: one of [`SIZES`] stays,
/// anything else (missing, zero, negative, 20, 500) is [`DEFAULT_SIZE`].
#[must_use]
pub fn normalize_size(requested: i64) -> u32 {
    SIZES
        .into_iter()
        .find(|s| i64::from(*s) == requested)
        .unwrap_or(DEFAULT_SIZE)
}

/// How many pages `total` rows make at `size` a page; never less than 1 (an
/// empty list is one empty page). `size` is normalized first.
#[must_use]
pub fn page_count(total: u64, size: i64) -> u32 {
    let size = u64::from(normalize_size(size));
    u32::try_from(total.div_ceil(size))
        .unwrap_or(u32::MAX)
        .max(1)
}

/// `page` held inside `1..=page_count`.
#[must_use]
pub fn clamp_page(page: i64, page_count: u32) -> u32 {
    let last = page_count.max(1);
    u32::try_from(page.max(1)).map_or(last, |p| p.min(last))
}

/// The page to show after the size changes from `old_size` to `new_size`:
/// the one holding the first row `page` showed, so that row stays on screen.
/// Both sizes are normalized; the caller clamps the answer to the new page
/// count ([`view`] does).
#[must_use]
pub fn page_after_resize(page: i64, old_size: i64, new_size: i64) -> u32 {
    let first_row = (u64::try_from(page.max(1)).unwrap_or(1) - 1)
        .saturating_mul(u64::from(normalize_size(old_size)));
    u32::try_from(first_row / u64::from(normalize_size(new_size)))
        .unwrap_or(u32::MAX)
        .saturating_add(1)
}

/// One cell of the numbered window.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "u32", from = "u32")]
pub enum Slot {
    /// A page to jump to (1-based).
    Page(u32),
    /// Pages left out ("…"); never fewer than two.
    Gap,
}

/// A slot as a number: its page, or `0` for a gap (how it crosses to the
/// dashboards).
impl From<Slot> for u32 {
    fn from(s: Slot) -> Self {
        match s {
            Slot::Page(p) => p,
            Slot::Gap => 0,
        }
    }
}

impl From<u32> for Slot {
    fn from(n: u32) -> Self {
        if n == 0 {
            Slot::Gap
        } else {
            Slot::Page(n)
        }
    }
}

/// The numbered window for `page` of `page_count`, in at most `slots` cells
/// (never fewer than [`MIN_SLOTS`]):
///
/// - every page, when they fit;
/// - otherwise the first page, a gap, `slots - 4` pages around the current
///   one (the odd one out goes after it), a gap, the last page;
/// - unless that would leave a gap standing for fewer than two pages: near
///   the start it is the first `slots - 2` pages, a gap, the last page, and
///   near the end the first page, a gap, the last `slots - 2` pages.
///
/// `page` is clamped first. With 7 slots: `1 2 [3] 4 5 … 50`,
/// `1 … 24 [25] 26 … 50`, `1 … 46 47 [48] 49 50`.
#[must_use]
pub fn window(page: i64, page_count: u32, slots: u32) -> Vec<Slot> {
    let count = page_count.max(1);
    let slots = slots.max(MIN_SLOTS);
    let page = clamp_page(page, count);
    let pages = |a: u32, b: u32| (a..=b).map(Slot::Page);
    if count <= slots {
        return pages(1, count).collect();
    }
    // `count > slots >= 5` from here on, so no subtraction below underflows.
    let edge = slots - 2;
    let middle = slots - 4;
    // The run around the current page, were it drawn between two gaps.
    let from = page.saturating_sub((middle - 1) / 2);
    let to = from + middle - 1;
    // A gap stands for at least two pages: a run that would leave fewer
    // between it and an end joins that end instead.
    if from < 4 {
        return pages(1, edge)
            .chain([Slot::Gap, Slot::Page(count)])
            .collect();
    }
    if to > count - 3 {
        return [Slot::Page(1), Slot::Gap]
            .into_iter()
            .chain(pages(count - edge + 1, count))
            .collect();
    }
    [Slot::Page(1), Slot::Gap]
        .into_iter()
        .chain(pages(from, to))
        .chain([Slot::Gap, Slot::Page(count)])
        .collect()
}

/// What was typed into "Go to page", as a page of a list whose last page is
/// `last_page`: a whole number is clamped into `1..=last_page`; anything else
/// is `None` (rejected: the list stays where it is). Outer whitespace is
/// ignored; ASCII, Arabic-Indic (٠–٩) and Eastern Arabic-Indic (۰–۹) digits
/// read; a sign, a decimal point or a thousands separator does not.
#[must_use]
pub fn go_to(typed: &str, last_page: u32) -> Option<u32> {
    let typed = typed.trim();
    if typed.is_empty() {
        return None;
    }
    let mut n: u32 = 0;
    for c in typed.chars() {
        let digit = match c {
            '0'..='9' => u32::from(c) - u32::from('0'),
            '\u{0660}'..='\u{0669}' => u32::from(c) - 0x0660,
            '\u{06F0}'..='\u{06F9}' => u32::from(c) - 0x06F0,
            _ => return None,
        };
        // A number too long to hold is past any last page: it clamps.
        n = n.saturating_mul(10).saturating_add(digit);
    }
    Some(n.clamp(1, last_page.max(1)))
}

/// What a list knows when it asks for its pager.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Query {
    /// The page asked for (1-based); out of range is clamped.
    pub page: i64,
    /// Rows per page as stored or requested; normalized.
    pub size: i64,
    /// Rows in the whole (filtered) list, when the list knows. With
    /// `has_more` it is only the rows loaded so far.
    pub total: Option<u64>,
    /// Rows on this page. Read only when `total` is unknown.
    #[serde(default)]
    pub shown: u32,
    /// Whether rows exist past what is counted: past this page when `total`
    /// is unknown, past `total` when it is the rows loaded so far.
    #[serde(default)]
    pub has_more: bool,
    /// Cells the numbered window may use (a gap is a cell).
    pub slots: u32,
}

/// Everything a pager draws.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    /// The page shown (1-based), clamped into range.
    pub page: u32,
    /// Rows per page, one of [`SIZES`].
    pub size: u32,
    /// Pages in the list; `None` when the total is unknown.
    pub page_count: Option<u32>,
    /// The last page "Go to page" may reach: the page count, or with an
    /// unknown total the furthest page known to hold rows (one past the
    /// known rows while more exist).
    pub last_page: u32,
    /// The first row shown, counted from 1; `0` when the page is empty.
    pub from: u64,
    /// The last row shown; `0` when the page is empty.
    pub to: u64,
    /// Rows in the list; `None` when unknown.
    pub total: Option<u64>,
    /// Whether Previous leads anywhere.
    pub has_prev: bool,
    /// Whether Next leads anywhere.
    pub has_next: bool,
    /// The numbered window. With an unknown total it ends in a gap while
    /// more rows exist.
    pub window: Vec<Slot>,
}

/// The pager for a list: its page clamped, its range, and its numbered window.
#[must_use]
pub fn view(q: &Query) -> View {
    let size = normalize_size(q.size);
    let Some(total) = q.total else {
        // A list that pages by limit and offset and counts nothing: the rows
        // up to the end of this page are what is known. The caller fetched
        // this page, so it is not clamped.
        let page = clamp_page(q.page, u32::MAX);
        let known = u64::from(page - 1) * u64::from(size) + u64::from(q.shown);
        return open_ended(q, size, page, known, q.shown == 0);
    };
    if q.has_more {
        // `total` is only the rows loaded so far: the page is held inside
        // them (a page past them waits on the last loaded page).
        let page = clamp_page(q.page, page_count(total, i64::from(size)));
        return open_ended(q, size, page, total, total == 0);
    }
    let count = page_count(total, i64::from(size));
    let page = clamp_page(q.page, count);
    let (from, to) = rows_of(page, size, total, total == 0);
    View {
        page,
        size,
        page_count: Some(count),
        last_page: count,
        from,
        to,
        total: Some(total),
        has_prev: page > 1,
        has_next: page < count,
        window: window(i64::from(page), count, q.slots),
    }
}

/// The first and last row of `page` in a list of `rows` rows; `(0, 0)` for
/// an empty page.
fn rows_of(page: u32, size: u32, rows: u64, empty: bool) -> (u64, u64) {
    if empty {
        return (0, 0);
    }
    let before = u64::from(page - 1) * u64::from(size);
    (before + 1, (before + u64::from(size)).min(rows))
}

/// A list whose total is not known: `known` rows are (everything up to this
/// page of a list that counts nothing, or the rows loaded so far), and
/// `q.has_more` says rows exist past them. There is no page count and no
/// total; the window covers the known pages, then the one after them and a
/// gap while more rows exist (the caller loads them when it is pressed).
fn open_ended(q: &Query, size: u32, page: u32, known: u64, empty: bool) -> View {
    // The pages the known rows fill, and never fewer than this one (an empty
    // page past the end of a list that counts nothing is still "this page").
    let known_pages = page_count(known, i64::from(size)).max(page);
    let (from, to) = rows_of(page, size, known, empty);
    // While more rows exist, the page after the known ones is there to press.
    let last_page = known_pages.saturating_add(u32::from(q.has_more));
    let slots = q.slots.max(MIN_SLOTS);
    let mut window = window(
        i64::from(page),
        last_page,
        // The trailing gap is one of the cells.
        if q.has_more { slots - 1 } else { slots },
    );
    if q.has_more {
        window.push(Slot::Gap);
    }
    View {
        page,
        size,
        page_count: None,
        last_page,
        from,
        to,
        total: None,
        has_prev: page > 1,
        has_next: page < last_page,
        window,
    }
}

#[cfg(test)]
mod tests;
