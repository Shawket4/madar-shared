use serde::Deserialize;

use super::*;

#[derive(Deserialize)]
struct ViewCase {
    name: String,
    query: Query,
    view: View,
}

#[derive(Deserialize)]
struct Vectors {
    sizes: Vec<u32>,
    default_size: u32,
    large_export_rows: u64,
    large_export: Vec<(u64, bool)>,
    normalize_size: Vec<(i64, u32)>,
    resize: Vec<(i64, i64, i64, u32)>,
    go_to: Vec<(String, u32, Option<u32>)>,
    window: Vec<(i64, u32, u32, Vec<Slot>)>,
    view: Vec<ViewCase>,
}

fn vectors() -> Vectors {
    serde_json::from_str(vectors::PAGING).unwrap()
}

#[test]
fn paging_vectors() {
    let v = vectors();
    assert_eq!(v.sizes, SIZES);
    assert_eq!(v.default_size, DEFAULT_SIZE);
    assert_eq!(v.large_export_rows, LARGE_EXPORT_ROWS);
    for (rows, want) in v.large_export {
        assert_eq!(is_large_export(rows), want, "is_large_export({rows})");
    }
    for (asked, want) in v.normalize_size {
        assert_eq!(normalize_size(asked), want, "normalize_size({asked})");
    }
    for (page, old, new, want) in v.resize {
        assert_eq!(
            page_after_resize(page, old, new),
            want,
            "page_after_resize({page}, {old}, {new})"
        );
    }
    for (typed, last, want) in v.go_to {
        assert_eq!(go_to(&typed, last), want, "go_to({typed:?}, {last})");
    }
    for (page, count, slots, want) in v.window {
        assert_eq!(
            window(page, count, slots),
            want,
            "window({page}, {count}, {slots})"
        );
    }
    for c in v.view {
        assert_eq!(view(&c.query), c.view, "{}", c.name);
    }
}

#[test]
fn the_default_is_one_of_the_sizes_and_they_ascend() {
    assert!(SIZES.contains(&DEFAULT_SIZE));
    assert!(SIZES.windows(2).all(|w| w[0] < w[1]));
    // The backend's list endpoints accept at least this many rows a request.
    assert_eq!(SIZES[SIZES.len() - 1], 200);
}

#[test]
fn page_count_rounds_up_and_is_never_zero() {
    assert_eq!(page_count(0, 25), 1);
    assert_eq!(page_count(1, 25), 1);
    assert_eq!(page_count(25, 25), 1);
    assert_eq!(page_count(26, 25), 2);
    assert_eq!(page_count(1240, 25), 50);
    assert_eq!(page_count(1240, 200), 7);
    // A size that is not allowed counts at the default.
    assert_eq!(page_count(100, 20), 4);
    assert_eq!(page_count(u64::MAX, 10), u32::MAX);
}

#[test]
fn clamp_page_holds_the_range() {
    assert_eq!(clamp_page(0, 50), 1);
    assert_eq!(clamp_page(-9, 50), 1);
    assert_eq!(clamp_page(1, 50), 1);
    assert_eq!(clamp_page(50, 50), 50);
    assert_eq!(clamp_page(51, 50), 50);
    assert_eq!(clamp_page(i64::MAX, 50), 50);
    assert_eq!(clamp_page(i64::MIN, 50), 1);
    // No pages is one page.
    assert_eq!(clamp_page(3, 0), 1);
}

/// Every window, for every page of every count up to 60 at every slot width
/// up to 11: the rules the vectors show by example.
#[test]
fn every_window_keeps_its_promises() {
    for slots in 0..=11u32 {
        let cells = slots.max(MIN_SLOTS) as usize;
        for count in 1..=60u32 {
            for page in 1..=count {
                let w = window(i64::from(page), count, slots);
                let at = format!("page {page} of {count} in {slots} slots: {w:?}");
                assert!(w.len() <= cells, "too wide, {at}");
                if count as usize <= cells {
                    assert_eq!(w.len(), count as usize, "every page fits, {at}");
                } else {
                    assert_eq!(w.len(), cells, "uses every cell, {at}");
                }
                assert_eq!(w.first(), Some(&Slot::Page(1)), "starts at 1, {at}");
                assert_eq!(w.last(), Some(&Slot::Page(count)), "ends at the last, {at}");
                assert!(
                    w.contains(&Slot::Page(page)),
                    "holds the current page, {at}"
                );
                // Pages ascend, and a gap stands for two pages or more.
                let mut before = 0u32;
                let mut gap = false;
                for s in &w {
                    match *s {
                        Slot::Gap => {
                            assert!(!gap, "two gaps in a row, {at}");
                            gap = true;
                        }
                        Slot::Page(p) => {
                            if gap {
                                assert!(p >= before + 3, "a gap hides one page, {at}");
                            } else {
                                assert_eq!(p, before + 1, "pages skip without a gap, {at}");
                            }
                            before = p;
                            gap = false;
                        }
                    }
                }
            }
        }
    }
}

/// With seven cells or more, the pages either side of the current one are
/// always there to press.
#[test]
fn seven_slots_show_both_neighbours() {
    for count in 1..=60u32 {
        for page in 1..=count {
            let w = window(i64::from(page), count, 7);
            if page > 1 {
                assert!(
                    w.contains(&Slot::Page(page - 1)),
                    "{page} of {count}: {w:?}"
                );
            }
            if page < count {
                assert!(
                    w.contains(&Slot::Page(page + 1)),
                    "{page} of {count}: {w:?}"
                );
            }
        }
    }
}

/// Changing the size keeps the first row of the old page on the new page,
/// whatever the two sizes.
#[test]
fn a_resize_keeps_the_first_visible_row() {
    for old in SIZES {
        for new in SIZES {
            for page in 1..=40i64 {
                let first_row = (u64::try_from(page).unwrap() - 1) * u64::from(old) + 1;
                let to = u64::from(page_after_resize(page, i64::from(old), i64::from(new)));
                let shown = ((to - 1) * u64::from(new) + 1)..=(to * u64::from(new));
                assert!(
                    shown.contains(&first_row),
                    "page {page} at {old} → page {to} at {new} loses row {first_row}"
                );
            }
        }
    }
}

/// A view with a known total never leaves its list: the page is in range,
/// the range is inside the total, and the two arrows agree with the page.
#[test]
fn a_known_total_view_is_consistent() {
    for size in SIZES {
        for total in [0u64, 1, 9, 10, 11, 24, 25, 26, 199, 200, 201, 1240] {
            for page in -1..=130i64 {
                let v = view(&Query {
                    page,
                    size: i64::from(size),
                    total: Some(total),
                    shown: 0,
                    has_more: false,
                    slots: 7,
                });
                let count = v.page_count.unwrap();
                assert_eq!(count, page_count(total, i64::from(size)));
                assert_eq!(v.last_page, count);
                assert!((1..=count).contains(&v.page));
                assert_eq!(v.has_prev, v.page > 1);
                assert_eq!(v.has_next, v.page < count);
                if total == 0 {
                    assert_eq!((v.from, v.to), (0, 0));
                } else {
                    assert!(v.from >= 1 && v.from <= v.to && v.to <= total);
                    assert!(v.to - v.from < u64::from(size));
                    assert_eq!(v.from, u64::from(v.page - 1) * u64::from(size) + 1);
                }
            }
        }
    }
}

#[test]
fn go_to_never_leaves_the_list() {
    for last in [0u32, 1, 2, 50, u32::MAX] {
        for typed in [
            "0",
            "1",
            "2",
            "49",
            "50",
            "51",
            "4294967295",
            "4294967296",
            "99999999999999999999",
        ] {
            let page = go_to(typed, last).unwrap();
            assert!(
                (1..=last.max(1)).contains(&page),
                "go_to({typed}, {last}) = {page}"
            );
        }
    }
}

#[test]
fn a_slot_crosses_as_a_number() {
    assert_eq!(
        serde_json::to_string(&vec![Slot::Page(1), Slot::Gap, Slot::Page(9)]).unwrap(),
        "[1,0,9]"
    );
    assert_eq!(
        serde_json::from_str::<Vec<Slot>>("[1,0,9]").unwrap(),
        vec![Slot::Page(1), Slot::Gap, Slot::Page(9)]
    );
}
