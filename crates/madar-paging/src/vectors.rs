//! The vector file this crate is pinned by, as bytes, for consumer tests (the
//! wasm build's node test runs it through the browser boundary).

/// `{"sizes": […], "default_size": n, "large_export_rows": n,
/// "large_export": [[rows, large], …], "normalize_size": [[asked, size], …],
/// "resize": [[page, old_size, new_size, new_page], …],
/// "go_to": [[typed, last_page, page | null], …],
/// "window": [[page, page_count, slots, [slot, …]], …],
/// "view": [{name, query, view}, …]}`. A window slot is a page number, or `0`
/// for a gap.
pub const PAGING: &str = include_str!("../vectors/paging_vectors.json");
