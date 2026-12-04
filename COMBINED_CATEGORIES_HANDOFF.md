# Combined categories on the POS: handoff (working document, remove before release)

Written 2026-12-04 about 11:30 EET by the third agent on the Linux box, for the Claude session that
finishes this feature on the MacBook. State everywhere: **built on local branches, not released**.
Branch in all four repos: `feat/combined-categories` (from `origin/main` of 2026-12-04).

## Next steps (resume here, in this order)

1. Check out `feat/combined-categories` in madar-shared, MadarRust, madar and MadarDashboard. Link the
   consumers to the local madar-shared branch with `dev/link.sh` (the link and the `Cargo.lock` changes
   it causes stay OUT of commits). v0.20.0 of madar-shared is NOT tagged: nothing builds against the
   git tag yet.
2. **Web screen (MadarDashboard)**: it exists and is committed (route `/menu/combined`, page, list,
   dialog, strings, tests; see "MadarDashboard" below for the tip and whether it is final or WIP).
   Still to run there: the whole `npx vitest run` once, `npm run lint`, `npx tsc --noEmit`; then
   re-sync the dev wasm from this branch (the .d.ts changed in madar-shared `4db7cd6`) and re-run tsc.
   Read the page once in a browser (EN 1440 and AR 412).
3. **Flutter dashboard screen (madar)**: NOT started. Only the two generated layers are committed
   (Dart API client `955ab84b`, dashboard bridge bindings `25b7b4fd`). Order of operations in
   "What is left > Flutter dashboard screen". It needs the web repo checked out with the web screen
   committed, because the Flutter nav and words are GENERATED from the web repo.
4. Re-run the order feature's suites in madar once at the end (see "madar > not verified").
5. End-to-end till read: `MADAR_OB_TESTS=combined_backend tool/offline_b_backend.sh` pattern (it
   passed here against a local backend without dashboard-made rows; the owner dropped the
   per-feature walk, so the dashboard-driven version waits for the one combined walk after all
   branches merge).
6. Vault notes (not started): a combined-categories section in `Features/Menu and catalog.md`
   (targeted edit; the menu-order feature adds its own section to the same note: re-read right before
   editing), `Memory/madar-combined-categories.md` (frontmatter `name`, `description`, `verified`,
   `tags`, `metadata.type: project`), one line in `Memory/MEMORY.md` (single targeted insert). Say
   "built, not released" everywhere.
7. Remove this file before release.

## The feature and the owner's decisions (settled 2026-12-04; do not reopen)

Combine several menu categories under one extra "combined category" that shows only on the POS
(e.g. "Drinks" = Hot coffee + Iced coffee + Tea). A selling shortcut for the teller.

1. A combined category is one more entry in the same row as the real categories: a card in Fast
   mode, a chip/tab in Standard. NOT a folder: tapping it does not open more categories.
2. It opens all items of the categories it combines, directly, category by category in the
   manager's order of members, each category's items in their usual order, with a small heading per
   category above its items.
3. The real categories all stay beside it. A category may be in more than one combined category.
4. Combined categories always come first in the row, before real categories; among themselves in an
   order the manager sets.
5. Org-wide setup in the dashboards' menu area, with a per-branch override: a branch can (a) hide an
   org combined category on its tills and (b) add combined categories that exist only at that branch.
6. POS only: the public menu, ordering site, shop sites, kitchen/KDS, receipts, reports and analytics
   never show or count them. Items keep their one real category.
7. The rules live in madar-shared (which combined categories a branch sees, their order, what each
   contains and in what sequence with headings, when it is hidden); the server, the POS core and both
   dashboards call that one rule.

### Defaults chosen for the owner (report them as NOT yet confirmed)
Arabic name auto-filled like category names; Fast-mode picture through the same resolution real
categories use, falling back to member categories' pictures; till search unaffected; inactive/deleted
members drop out and a combined category with no visible items is hidden; managed in BOTH dashboards
next to categories (create, rename, choose and order members, order the combined categories, delete,
plus the branch override), guarded by `menu.categories.*`, not plan-gated.

### Feature-specific rules (from the brief)
- Delivered to the till through an additive channel, never fake rows among real categories; nothing
  that reads `categories` (public menu, kitchen routing, deals, combos, reports) is affected. Works
  offline from the till's mirror; POS-visible tables have `sync_emit` and a `catalog_revision` bump;
  RLS on new tables.
- The Sell screen's 308-case size matrix (`packages/features/order/test/sell_size_matrix.dart`,
  `MADAR_SIZES=full`) must hold in Fast and Standard.
- The menu-order feature (another branch, not visible here) adds an ITEM order rule to madar-catalog
  and a heading widget to the Sell screen in its own file (`menu_sections.dart`). Our shared-crate
  additions are in their own module (`combined.rs`), `sell_screen.dart` edits are minimal (listed
  below). Once both merge, the item sequence inside a combined category should follow that item rule.

## The design as built

### madar-shared: `madar_catalog::combined` (`crates/madar-catalog/src/combined.rs`)
Inputs (serde, every optional field defaulted; TypeScript names in brackets):
- `Combined` [`CombinedCategoryIn`]: `id, name, name_translations, branch_id (None = the
  organisation's), display_order, category_ids (ordered members), hidden_branch_ids, image_catalog_key`.
- `MenuCategory` [`CombinedMenuCategory`]: `id, name, name_translations, is_active, deleted_at, has_picture`.
- `MenuItem` [`CombinedMenuItem`]: `id, category_id, is_active, available, deleted_at`.

Functions:
- `listed(all, branch, locale) -> Vec<Listed{index, hidden}>` [`CombinedListed`]: what a MANAGER lists,
  in order. `branch = None`: the organisation's only. `Some(branch)`: the organisation's (each flagged
  `hidden` when that branch hides it), then that branch's own; another branch's own never.
- `for_branch(all, branch, locale) -> Vec<usize>`: what a branch's tills are OFFERED (the
  organisation's it does not hide, then its own). The server uses this for the feed.
- `sections(...)`, `picture(...)`: one combined category laid out; picture sources
  `override_catalog | matched | category | none` [`CombinedPictureSource`].
- `shown(all, branch, categories, items, locale) -> Vec<Shown{id, name, sections[{category_id, name,
  item_ids}], picture{source, catalog_key, category_id}}>` [`CombinedShown`, `CombinedSection`,
  `CombinedPicture`]: what a TILL shows. A member that is off, deleted or has nothing to sell is left
  out; a combined category with nothing to sell is not in the answer.
- `row(shown, category_ids) -> Vec<Entry{kind: combined|category, id}>` [`CategoryRowEntry`,
  `CategoryRowKind`]: the till's row, combined first, then every real category in the order given.
- `cmp(Key, Key)`: the order (organisation's before a branch's own, then `display_order`, name, id).
- Vectors: `crates/madar-catalog/vectors/combined_category_vectors.json` (10 listing, 17 shown, row
  cases), also run through the wasm by `node/vectors.test.mjs`.
- madar-web, `full` package only (the `public` package exports none): `combined_listed(all, branch,
  locale)`, `combined_shown(all, branch, categories, items, locale)`, `category_row(shown, category_ids)`.

### Backend (MadarRust)
Migrations (range `2026120413xxxx` reserved for this feature):
- `20261204130000_uq_categories_org_id_id.sql`: `-- no-transaction`, `CREATE UNIQUE INDEX
  CONCURRENTLY IF NOT EXISTS uq_categories_org_id_id ON categories (org_id, id)` (the composite key a
  member row points at).
- `20261204130100_combined_categories.sql`: three tables, all with `org_id`, RLS
  `tenant_isolation` (flat form), grants to `madar_app`, `sync_emit` triggers, deferred
  `catalog_revision_bump` constraint triggers:
  - `combined_categories (id, org_id, branch_id NULL = the organisation's, name 1..80,
    name_translations jsonb, display_order, image_catalog_key, created_at, updated_at)`;
  - `combined_category_members (combined_category_id, category_id, org_id, position)`, composite FKs
    so a member is a category of the SAME organisation;
  - `combined_category_branch_hides (combined_category_id, branch_id, org_id, created_at)`.

How the list reaches a till: **no new feed row type.** The branch's offered list rides as the
additive key `combined_categories` on the `branch_settings` row the till already holds
(`src/sync/pull/projection.rs`, filled by `menu::combined::for_branches`, which runs the shared
`for_branch`). Each element: `{id, name, name_translations, branch_id, display_order, category_ids,
image_catalog_key}`. Every write re-emits the settings row of the branches it reaches, once per
branch per transaction (`sync_touch_combined_categories`, deduped through the transaction-local
setting `madar.combined_touched`): an organisation's one touches every branch, a branch's own and a
hide touch that branch. So nothing was added to `sync_live_rows()`, `sync_live_rows_for_branch()`,
`sync_live_rows_since()`, `sync_types()` or `sync_changes_type_check`: a full sync, a new device and
a branch-scoped pull all get the list with the `branch_settings` row. Proof: `tests/combined_categories.rs`
`an_organizations_combined_category_reaches_every_branchs_tills` (a full `pull_core` with no cursor)
and `edits_reach_the_till`.

**Merge hazard, tell the order-flow feature:** the migration re-creates `sync_source_tables()` by a
text `replace()` on its current definition (adds `combined_categories`, `combined_category_members`,
`combined_category_branch_hides -> branch_settings` after the `kitchen_stations` line, and RAISES if
the anchor line is missing). If the order-flow migration (`2026120415xxxx`) re-creates
`sync_source_tables()` from a literal body and runs AFTER this one, it silently drops these three
rows: its body must include them. `tests/tills_migration_tests.rs` reads the `-- SOURCE TABLES`
header of `20261204130100` (one `include_str!` line added).

Endpoints (`src/menu/combined.rs`, routes in `src/menu/routes.rs`, all under JWT; tag `menu`):
- `GET /combined-categories?org_id=` -> `CombinedCategory[]` (the organisation's and every branch's
  own): `id, org_id, branch_id, name, name_translations, display_order, image_catalog_key,
  category_ids, hidden_branch_ids, created_at, updated_at`.
- `POST /combined-categories` `{org_id, branch_id?, name, name_translations?, category_ids,
  image_catalog_key?}` -> 201, last in its scope's order.
- `PATCH /combined-categories/{id}` `{name?, name_translations?, category_ids? (whole list,
  replaces), image_catalog_key? (string picks, null = automatic)}`.
- `DELETE /combined-categories/{id}` -> 204.
- `PUT /combined-categories/order` `{org_id, branch_id?, ordered_ids}`: every id of that scope
  exactly once (else 400); answers the whole org list.
- `PUT | DELETE /combined-categories/{id}/hidden-branches/{branch_id}`: hide / show an organisation's
  one at a branch; both answer the `CombinedCategory`.
- Refusals 422 with `code`: `COMBINED_CATEGORY_NAME`, `COMBINED_CATEGORY_UNKNOWN_CATEGORY`,
  `COMBINED_CATEGORY_TOO_MANY` (200 members, 200 per org), `CATEGORY_IMAGE_UNKNOWN_KEY`,
  `COMBINED_CATEGORY_NOT_ORG_WIDE`.
- Guards: read `categories:read`, create `categories:create`, edit/reorder/hide/show
  `categories:update`, delete `categories:delete` (the dashboards' `Cap.menuCategories{Read,Create,
  Edit,Delete}`); same org; a branch's own and a hide also need access to that branch. Not plan-gated.

### POS core and bridges (madar)
- `rust-core/crates/madar-core/src/combined.rs`: reads the key `combined_categories` from the till's
  own `branch_settings` row and runs the shared rule over the till's mirror (works offline).
  `MadarCore::list_combined_categories() -> Vec<CombinedCategoryView{id, name, item_count,
  sections[{category_id, name, item_ids}], image_source, image_catalog_key, local_image_path}>` and
  `MadarCore::category_row() -> Vec<CategoryRowEntryView{kind: "combined"|"category", id}>`.
- POS bridge (`madar-frb/src/api/catalog.rs`): `listCombinedCategories()`, `categoryRow()`.
- Dashboard bridge (`madar-frb-dashboard/src/api/rules.rs`), both `#[frb(sync)]`, JSON in and out:
  `combined_listed(combined_json, branch: Option<String>, locale) -> "[{index, hidden}]"`,
  `combined_shown(combined_json, branch, categories_json, items_json, locale) -> "[CombinedShown]"`
  (`[]` for input that does not parse). Dart: `rules.combinedListed(...)`, `rules.combinedShown(...)`
  from `package:rust_bridge_dashboard/rules.dart`. There is no `category_row` on the dashboard bridge.
- `rust-core/crates/madar-core/tests/combined_backend.rs` (`backend-tests` feature, `#[ignore]`): the
  real core against a real backend: arrives, manager's order, headings, row, offline, hide/show,
  branch's own after the organisation's, delete. With `MADAR_OB_COMBINED="A|B"` it also asserts the
  till shows those names in that order (what a dashboard made before it ran).

### The Sell screen
- `OrderState` (`order_providers.dart`) gained `combinedCategories`, `categoryRow`, `combinedById(id)`,
  loaded from the bridge with the menu.
- New file `packages/features/order/lib/src/sell_combined.dart` (`part of sell_screen.dart`):
  `kRowCombined`, `_sellGridDelegate` and `_CombinedCatalog` (one `CustomScrollView` keyed
  `PageStorageKey('sell-combined-<id>')`: per section a `MadarSectionHeader` keyed
  `combined-heading-<categoryId>` with "N items", then the usual `SellTile` grid).
- Exactly what was touched in `sell_screen.dart` (84 insertions, 36 deletions against main):
  1. `part 'sell_combined.dart';`
  2. `_MenuGridState.build`: `open` is the selected id only while the row still holds it; a local
     `items(categoryId, query)` picks `_CombinedCatalog` (a combined id, no search) or `_Catalog`; the
     two `_Catalog(...)` call sites became `items(...)`; the chips get `selected: open`.
  3. `_CategoryChips` (Standard): draws the core's `categoryRow` (keys `<kind>-chip-<id>`, e.g.
     `combined-chip-<id>`, `category-chip-<id>`) instead of filtering `categories` itself.
  4. `_CategoryBoxes` (Fast): draws `categoryRow`; a combined entry is a `_CategoryBox` keyed
     `combined-box-<id>` with its name, "N items", catalogue art or local picture.
  5. `_CategoryBar`: title and count read the combined category when the open id is one.
  Search is unchanged (a query always shows the plain catalog).
- Tests: `test/combined_category_scenes.dart` (part of `sell_render_test.dart`, 10 scenes),
  a combined step in `test/sell_size_matrix.dart`, harness fakes in `sell_harness.dart` and
  `app_core/lib/testing.dart`.
- Screenshots made on the Linux box (not in git): Fast and Standard, closed and open, EN and AR
  (`/home/apex/work/combined-cats/shots/pos/*.png`).

## Per repo: commits, what was verified, what was not

### madar-shared (tip: this handoff commit; code tip `4db7cd6`)
- `ac49ef1` FINAL: the rule, vectors, madar-web exports, CHANGELOG entry "v0.20.0 (not tagged yet)".
  Verified earlier on this box: fmt, clippy all-features, 338 tests, 96 node tests through the wasm,
  `cargo deny` ok.
- `4db7cd6` FINAL: TypeScript names of nested types (`sections: CombinedSection[]`, `picture:
  CombinedPicture`, `source: CombinedPictureSource`, `kind: CategoryRowKind`; before, the .d.ts named
  undeclared `Section`, `Picture`, `PictureSource`, `EntryKind`). Types only. Verified: `cargo fmt
  --all`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` clean,
  `cargo test -p madar-catalog --all-features --locked` 70 passed. NOT re-run after it: the whole
  workspace test run and the node vector tests (the wasm's behaviour did not change).
- This file: remove before release.

### MadarRust (tip `2842a21`)
- `d3b0edd` hand-written backend (message says WIP), `6f223a8` openapi.json (generated; 4 paths, 4
  schemas added), `2842a21` `.sqlx` data + migrations renamed to `2026120413xxxx` + test edits
  (message says "WIP, not verified to build"). **The messages are stale: I verified the tip and it
  needed no change, so there is no later commit.** Treat the tip as final:
  - migrations apply on a fresh throwaway DB;
  - `cargo sqlx prepare --check --workspace -- --all-targets` rc=0 (sqlx-cli 0.8.x);
  - `cargo run --bin export-openapi` from this worktree: ZERO diff against the committed openapi.json;
  - 23 targeted suites, 240 tests, all passed: combined_categories 8, compat_contract_tests 4,
    db_phase1_tests 14, db_phase2_tests 6, fastpath_tests 10, menu_cache_tests 3,
    menu_catalog_sync_tests 9, menu_full_feed_tests 2, openapi_contract_test 6, openapi_test 2,
    public_menu_cache_tests 4, rls_tests 4, route_guard_tests 2, sync_pull_gaps_tests 14,
    sync_pull_tests 22, teller_pick 25, tills_legacy_tests 3, tills_migration_tests 29,
    category_image_tests 18, legacy_catalog_tests 3, menu 39, combos_public_menu_tests 6,
    menu_display_tests 7. `combined_categories` covers: reaches every branch's tills, a branch hides
    and adds its own, edits reach the till, one write is one emit and moves the revision, nothing an
    old till or a customer reads changes (byte-compared, public endpoints included), capabilities and
    another org, a branch manager reaches only their branch, the database keeps organisations apart.
  - clippy: `cargo clippy --all-targets --locked -- -D warnings` FAILS, on 6 lines of `origin/main`
    in files this feature never touched (`src/delivery/public.rs:2243`, `src/delivery/snapshot.rs:1155`,
    `src/loyalty/taps/staff.rs:461`, `src/menu/dose.rs:147`, `src/orders/handlers.rs:5005`,
    `src/tickets/mod.rs:989`; rustc 1.98.1 lints; CI's clippy is advisory). Without `-D warnings`
    there is no warning in any file of this feature.
- NOT run: the full 169-binary suite (forbidden on that box).

### madar (tip `25b7b4fd`)
- `4d8e7843` hand-written: core, POS bridge API, dashboard bridge rule functions, Sell screen, tests
  (message says WIP). `88c3d0cc` POS bridge bindings (generated). `fb618a96` madar-api regenerated
  (generated) BUT it also carries hand-written `sell_combined.dart` (split out of `sell_screen.dart`)
  and a `sell_size_matrix.dart` edit: a stopped agent's checkpoint mixed them; not split afterwards.
  `955ab84b` FINAL, generated: Flutter dashboard API client (`packages/dashboard_api`; the spec is
  this branch's `openapi.json`; it also brings the tap-to-identify `WaitingTap` fields main's backend
  spec already had). `25b7b4fd` FINAL, generated: dashboard bridge bindings (300-line diff).
- Verified at the tip's Rust and the Sell code (messages saying "not verified" are stale):
  - `cargo test -p madar-core --locked`: 1495 lib tests + 13 integration tests, 0 failed;
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean;
  - `cargo deny check`: advisories, bans, licenses, sources ok;
  - the full size matrix: **308 of 308 pass**, Fast and Standard (`flutter test --no-pub
    --dart-define=MADAR_SIZES=full -j 2 test/sell_sizes_{0,1,2,3}_test.dart` in
    `packages/features/order`). The 12 short-window failures reported earlier ("the second section
    cannot be reached", `short1000x480` and others) were the test's own scrolling; the fix
    (`scrollUntilVisible` on the combined page's scrollable, and finding the All chip off-stage) is in
    `fb618a96`;
  - `python3 tool/gen_dashboard_api.py --check` clean before the regeneration; regenerated 13 files;
  - `bash tool/gen-bindings-dashboard.sh` with the shared link visible from the repo root; its
    `cargo check -p madar_frb_dashboard` passed; a debug `libmadar_frb_dashboard.so` built from the
    branch contains `combined_listed` and `combined_shown`;
  - `combined_backend` (the real core against a local backend built from the MadarRust branch):
    1 passed (arrival, order, headings, row, offline, hide/show, branch's own, delete).
- NOT verified: the order feature's main suites after `fb618a96` (an earlier agent ran 511 tests
  green BEFORE the split into `sell_combined.dart`; only the size matrix was re-run after it);
  `flutter analyze`; the dart format check; `packages/dashboard_api` tests after regeneration;
  `packages/rust_bridge` host tests; the old-client API check (`tool/old_client_api_check.sh`).

### MadarDashboard (tip `488fa7b1`, WIP only because its last checks were not re-run)
- `1d7eaec3` FINAL, generated: the orval client for the 7 operations.
- `9f2100b7` (WIP checkpoint: route, nav, prefetch, strings, rule wrapper, list, dialog, page),
  `19aed144` (route tree, generated), `7a4ddb42` (page, dialog and public-bundle tests),
  `488fa7b1` (WIP checkpoint: the dialog's item count passes `count:` by name for Arabic plurals;
  `/menu/combined` rows in the keys-match SAMPLE). Built by a sub-agent from the brief copied in the
  appendix; its own full account is the appendix at the end of this file.
- Run by the sub-agent (NOT re-run by me): `npx tsc --noEmit` clean and `npx vitest run
  src/features/menu/combined` 82 passed (rule 34, page 22, dialog 14, public-untouched 12), both
  BEFORE the one-line change in `488fa7b1`; `npx vitest run src/i18n` 32 passed after it;
  `src/lib/route-prefetch.test.ts` + `src/config` 249 passed; eslint clean on the feature folder;
  `src/lib/prefetch/keys-match.test.tsx` 22 passed, 1 failed (`/menu/items/$itemId`: vite refused
  the lottie wasm because `node_modules` was a symlink on that box; both `/menu/combined` rows pass;
  not confirmed on a clean tree).
- NOT run: tsc and `combined-dialog.test.tsx` after `488fa7b1`; the whole `npx vitest run`;
  `npm run lint`; `scripts/check-shared-vectors.sh`; any build; a browser look; the page against a
  real backend. To finish: `npx tsc --noEmit`; `npx vitest run src/features/menu/combined src/i18n
  src/config src/lib/prefetch src/lib/route-prefetch.test.ts`; `npm run lint`; `npx vitest run` once.
  If all four are green, `488fa7b1` stands as final.

## What is left, in detail

### Web management screen (MadarDashboard): finish and verify
What exists (all under `src/features/menu/combined/`): `rule.ts` (wrappers: `listedCombined`,
`branchListedCombined`, `tillCombined`, `inTillOrder`; all ordering, the per-branch list, the hidden
flag, names and the till preview come from `rules.combined_listed` / `rules.combined_shown` /
`rules.category_order`), `queries.ts` (`combinedListParams`, `invalidateCombined` = only
`/combined-categories`, `setCombinedList`, `prefetchCombinedCategories`), `combined-categories-page.tsx`,
`combined-list.tsx` (`CombinedReorderList` optimistic reorder with `PUT /combined-categories/order`;
`OrganisationAtBranchList` with the show/hide switch), `combined-dialog.tsx` (Zod + React Hook Form:
name ≤ 80, Arabic name, ordered members, picture Automatic or a catalogue pick, live "What the till
opens" preview), `combined-picture.tsx`, `sortable.tsx`, tests (`*.test.tsx`, `rule.test.ts`,
`public-untouched.test.ts`). Also: route `src/routes/_app/menu/combined.tsx`, nav entry in
`src/config/nav.ts` (`{caps: [Cap.menuCategoriesRead], module: "pos", to: "/menu/combined", labelKey:
"nav.combinedCategories", icon: Combine}` right after Items), `src/lib/prefetch/menu.ts`,
`category-image-field.tsx` now exports `CategoryImageLibrary`, strings `nav.combinedCategories` and
`menu.combined.*` (54 keys) in `src/i18n/locales/{en,ar}.json`.
Design: the scope is the shell's branch picker. All branches = the organisation's list (reorder,
edit, delete, "Hidden at N branches", "Not shown on the till" badge when the rule shows nothing).
A branch = two sections: "From the organisation" (read-only rows with the switch "Show on this
branch's tills": off = `PUT .../hidden-branches/{branch}`, on = `DELETE`) and "Only at <branch>"
(add / edit / delete / reorder with `branch_id`). Write controls gated by
`Cap.menuCategories{Create,Edit,Delete}` (at a branch: `useAuthzAt(branchId)`).
data-testids: `combined-categories-page` (with `data-scope`), `combined-add`, `combined-add-empty`,
`combined-org-list`, `combined-branch-org-list`, `combined-branch-own-list`, `combined-row-<id>`,
`combined-name-<id>`, `combined-not-shown-<id>`, `combined-hidden-count-<id>`,
`combined-till-line-<id>`, `combined-edit-<id>`, `combined-delete-<id>`,
`combined-show-switch-<id>`, `combined-dialog`, `combined-field-name`, `combined-field-name-ar`,
`combined-field-members`, `combined-member-<categoryId>`, `combined-member-add-<categoryId>`,
`combined-member-remove-<categoryId>`, `combined-picture-choose`, `combined-picture-automatic`,
`combined-preview`, `combined-preview-section-<categoryId>`, `combined-save`.
To do: run the whole suite, lint and tsc; re-sync the dev wasm (below) so the feature can drop its
own `TillCombined` typings in `rule.ts` if wanted (optional); look at it in a browser.
The dev wasm: `src/lib/rules/wasm/**` in that worktree holds a LOCALLY built wasm (uncommitted,
never commit it). On the Mac: in madar-shared `bash scripts/build-wasm.sh` (needs the pinned nightly,
wasm-bindgen-cli 0.2.129 and `wasm-opt`), then in MadarDashboard `node scripts/sync-rules.mjs
<madar-shared>/dist local-feat-combined-categories`. The release vendors the RELEASE wasm with
`npm run sync:rules` after the tag.

### Flutter dashboard screen (madar): not started. Order of operations
The Flutter dashboard's nav and words are GENERATED from the web repo, so the web screen's commits
must be checked out first.
1. `node tool/gen_dashboard_nav.mjs --web <MadarDashboard checkout>` (writes
   `packages/dashboard_core/lib/src/generated/nav.dart`; check the "pages the Flutter dashboard has
   no page for yet" skip list at the top of the script does not hide `/menu/combined`), and
   `python3 tool/sync_dashboard_i18n.py --web <MadarDashboard checkout>` (copies the web's
   `menu.combined.*` and `nav.combinedCategories` into `packages/dashboard_core/assets/i18n/{en,ar}.json`).
   Both default to `/Users/shawket/Desktop/Madar/MadarDashboard`. Also run
   `python3 tool/gen_dashboard_caps.py --check`. Generated output goes in its own commit.
2. Read `docs/fdash/SPEC.md`, `docs/fdash/PATTERNS.md`, `docs/fdash/AGENT_BRIEF.md`. Build a new unit
   `combined` in `packages/dashboard_features/catalog_menu`:
   `lib/src/combined/{combined_rule,combined_providers,combined_page,combined_dialog}.dart`,
   `lib/src/mock/combined_mock.dart` (+ its line in `lib/src/mock/register.dart`), a `DashRoute` for
   `/menu/combined` in `lib/src/routes.dart` (`titleKey: 'menu.combined.title'`, `module:
   OrgModule.pos`, `prefetch:` warming exactly the page's reads), tests under `test/combined/`
   (`support.dart`, page, dialog, mock, shots), `docs/fdash/divergences/catalog_menu-combined.md`,
   inventory rows in `docs/fdash/inventory/catalog_menu.md`.
3. Port the web page 1:1 (same strings, same sections, same gating). Pieces that already exist to
   reuse: `menuCategoriesProvider(orgId)`, `categoryImageLibraryProvider`, `MenuPaths` /
   `watchMenuPath` / `ref.menuInvalidate.paths(['/combined-categories'])`
   (`shared/menu_queries.dart`; add a `combinedCategories` path constant), `branchesProvider`,
   `currentScopeProvider` (`scope.branchId`), `authzProvider` and `authzAtProvider(branchId)`
   (`.value ?? Authz.none`), `CategoryImageTile` (`items/items_widgets.dart`), `CategoryArt` /
   `CategoryPicture` (`shared/category_picture.dart`), the library grid inside
   `shared/category_image_field.dart` (private `_Library`: export or copy), `MenuBilingualField`,
   `items/category_reorder_list.dart` (the reorder UX to copy), `showDashDialog`, `showDashConfirm`,
   `DashToast`. The items for the till preview: `GET /menu-items?org_id` (the web uses
   `useListMenuItems`; `api.menu.listMenuItems(orgId:)`), give it a provider keyed by the org.
   New reads: `api.menu.listCombinedCategories(orgId:)`. Writes: `createCombinedCategory`,
   `updateCombinedCategory`, `deleteCombinedCategory`, `reorderCombinedCategories`,
   `hideCombinedCategory`, `showCombinedCategory` (all generated in `955ab84b`).
4. The rule: never sort or filter in Dart. `rules.combinedListed(combinedJson:, branch:, locale:)`
   and `rules.combinedShown(combinedJson:, branch:, categoriesJson:, itemsJson:, locale:)`; pass the
   API objects' `toJson()` lists, adding `has_picture` per category (true when the category's
   resolved image is not `none`), as the web's `rule.ts` does. `meal_model.dart` shows the JSON
   calling pattern (`rules.comboQuote`).
5. The mock handlers must behave like `MadarRust/src/menu/combined.rs` (caps
   `menu.categories.{read,create,edit,delete}`, same org, branch access, the 422 codes, the reorder
   400 when the ids are not exactly the scope's, state that persists).
6. House rule from the owner for Flutter: Riverpod, no `setState` (the existing dashboard dialogs do
   use `setState`; write the new form state as a Riverpod `Notifier`), design-system components, EN
   and AR, correct right-to-left.
7. Tests run the Rust rules for real: they load `rust-core/target/release/libmadar_frb_dashboard.dylib`
   (build: `cargo build -p madar_frb_dashboard --release --manifest-path rust-core/Cargo.toml` FROM
   THIS BRANCH with the shared link on) or the file named by `MADAR_DASHBOARD_DYLIB`. Run tests only
   through `python3 tool/fdash_test.py packages/dashboard_features/catalog_menu test/combined/...`
   and `--analyze`. Also run the shell's nav / route / prefetch-audit tests
   (`apps/dashboard/test/shell/nav_test.dart`, `apps/dashboard/test/prefetch_audit_test.dart`,
   `packages/dashboard_core/test/{nav_caps,routes}_test.dart`) and `packages/dashboard_api` tests.

### Tests still owed
Web: whole-suite run. Flutter dashboard: everything in step 7. POS: the order feature's main suites
once more (`flutter test --no-pub` in `packages/features/order`, without the four size shards),
`flutter analyze .`, the dart format check, `packages/rust_bridge` host tests.

### End-to-end till read
`MADAR_OB_TESTS=combined_backend tool/offline_b_backend.sh` (set `MADAR_RUST`, `MADAR_OB_SOURCE_DB`
to a throwaway seeded DB; never a production copy). With rows made in a dashboard first:
`MADAR_OB_COMBINED="Drinks|Quick bites"`. The owner dropped the per-feature walk: the dashboard-driven
run belongs to the one combined walk after all branches merge.

### Release steps for the owner (in order, none done)
1. madar-shared: remove this file, tag `v0.20.0` (format first), release the wasm.
2. MadarRust: bump the shared pin to v0.20.0 (`Cargo.toml` + `Cargo.lock`), merge, deploy (two
   migrations; `20261204130000` is `CREATE INDEX CONCURRENTLY`).
3. MadarDashboard: `npm ci`, `npm run sync:rules` (the release wasm), merge, release.
4. madar: bump the shared pin in `rust-core`, re-run both bindings generators (expect no diff),
   release the POS and the Flutter dashboard.

## Traps hit, and commands that work

- **Shared link for FRB generation.** The generator runs from a package subfolder and cargo reads
  `.cargo/config.toml` from the current directory upward. A link only at `rust-core/.cargo/config.toml`
  is invisible to it: it cannot resolve the new shared crate, still prints "Done!", and writes a wrong
  file with thousands of changed lines. Put the same link at `<madar>/.cargo/config.toml` while
  generating (never commit it). POS: `bash tool/gen-bindings.sh`. Dashboard:
  `bash tool/gen-bindings-dashboard.sh`. FRB codegen is pinned `=2.13.0`. A clean branch regenerates
  with zero diff; a huge diff means the link is not visible.
- **sqlx**: `cargo sqlx prepare --workspace -- --all-targets` needs sqlx-cli 0.8.x (0.9 writes another
  format) and `DATABASE_URL` on a throwaway cluster migrated from scratch; `#[sqlx::test]` copies
  `template1`, so migrate BOTH `madar` and `template1` there (`sqlx migrate run`) after a migration
  changes; a checksum error in tests means the template is stale.
- **Scripts used on the Linux box** (in `/home/apex/work/combined-cats/`, not in git; paths and ports
  are that box's): `env-backend.sh`, `env-core.sh`, `verify-backend.sh` (migrate, prepare --check,
  export-openapi zero-diff, clippy, suites), `run-backend-suites.sh` (`SUITES="a b" ...`, nextest per
  suite), `verify-core.sh` (core tests, clippy, deny), `walk/backend.sh` + `walk/seed.py` (a local
  backend on a throwaway DB, seeded through `/orgs/provision`). On a Mac: your own target dirs and
  your own throwaway Postgres (the repo docs use port 5433), `.dylib` instead of `.so`.
- **Never** `cargo fmt` in MadarRust or `madar/rust-core`; never `dart fix` in madar (both corrupt
  those repos). `cargo fmt` IS required in madar-shared.
- A shared cargo target between worktrees caches `madar_frb_dashboard`'s build-script output with
  another worktree's `exports.map` path (link error "version-script: file not found"): `cargo clean
  -p madar_frb_dashboard`, rebuild. Not an issue with a target dir of your own.
- `wasm-opt` (binaryen) was not installed on the Linux box; the dev wasm there was built without the
  size pass. Irrelevant for the release wasm.
- `openapi.json`: build `export-openapi` from YOUR worktree and check it holds the 4
  `/combined-categories` paths before regenerating any client.
- MadarRust `-D warnings` clippy fails on main's own code with rustc 1.98.1 (see above): compare
  against the files you touched, do not "fix" the others on this branch.
- In MadarDashboard on the Linux box `node_modules` was a symlink to another checkout (no `npm ci`
  there). On the Mac use a normal install.

## Rules that still apply

- Local commits only. **No pull requests, tags, merges, deploys, workflow runs or re-runs.** The main
  session pushes the branches.
- Generated files in their own commits (openapi.json, orval client, madar-api, FRB bindings, the Dart
  dashboard client, route tree, generated nav and i18n assets).
- Never commit the locally built wasm (`MadarDashboard/src/lib/rules/wasm/**`) or the dev link
  (`.cargo/config.toml`, the `Cargo.lock` changes it causes).
- Old tills keep working: new request fields optional, response keys additive.
- No business logic in the UI: the dashboards call the shared rule (wasm / dashboard bridge).
- No per-feature walk: the owner dropped it; one combined walk after all branches merge.
- Do not edit the vault's `Code maps/` or `Reference/`; no git commands in the vault; no secrets there.

## Open questions and my own decisions

- The six unconfirmed defaults above.
- The backend keeps a combined category whose members are all gone (it lists in the dashboard with
  "Not shown on the till"); the till simply does not show it.
- Limits chosen by the earlier agent: 200 members per combined category, 200 combined categories per
  organisation.
- The web dialog requires at least one category to save (the server accepts none).
- Two branches' histories carry stale "WIP / not verified" commit messages for states that I verified
  (MadarRust `2842a21`, madar `4d8e7843`, `fb618a96`); I did not rewrite history.

## Appendix: the web sub-agent's own progress file (verbatim, Linux-box paths)

## STATE-web: web dashboard screen for combined categories

Last updated: 2026-12-04 ~11:10 EET. HANDED OFF (stopped on request; the feature moves to another machine). Nothing is running.

Worktree: `/home/apex/work/combined-cats/MadarDashboard` (branch `feat/combined-categories`). Not pushed.
Brief: `briefs/web-dashboard.md` + overrides (commit locally at checkpoints, explicit `git add <path>`, never `src/lib/rules/wasm/**`,
route tree in its own commit, no push/PR/tag; every command with a timeout; no Playwright/servers; data-testids for the walk).

### Commits (on top of `1d7eaec3` API client, generated)
- `9f2100b7` WIP checkpoint: route, nav entry, prefetch entry, i18n en/ar, rule wrapper, queries, sortable, picture, list, dialog, page.
- `19aed144` Route tree: /menu/combined (generated, own commit).
- `7a4ddb42` page, dialog and public-bundle tests (+ the member-list revalidation fix in the dialog).
- `488fa7b1` WIP checkpoint: the dialog's item count passes `count:` by name (Arabic plurals), `/menu/combined` in the keys-match SAMPLE.
  It is "WIP" ONLY because tsc and `combined-dialog.test.tsx` were not re-run after its one-line change (a parameter rename
  in `combined-dialog.tsx`), and the whole suite + `npm run lint` were never run. No known failing test of the feature.

Working tree after the last commit: only the 12 dev wasm files under `src/lib/rules/wasm/**` (never commit). No `dist/`.

### Files
Created:
- `src/features/menu/combined/rule.ts` (wasm wrappers: `listedCombined`, `branchListedCombined`, `tillCombined`, `inTillOrder`)
- `src/features/menu/combined/rule.test.ts`
- `src/features/menu/combined/queries.ts` (`combinedListParams`, `invalidateCombined`, `setCombinedList`, `prefetchCombinedCategories`)
- `src/features/menu/combined/sortable.tsx` (`SortableList`, `SortableRow`: drag + up/down, used by the page list and the dialog's members)
- `src/features/menu/combined/combined-picture.tsx`
- `src/features/menu/combined/combined-list.tsx` (`CombinedReorderList`, `OrganisationAtBranchList`)
- `src/features/menu/combined/combined-dialog.tsx`
- `src/features/menu/combined/combined-categories-page.tsx`
- `src/features/menu/combined/combined-categories-page.test.tsx`, `combined-dialog.test.tsx`, `public-untouched.test.ts`
- `src/routes/_app/menu/combined.tsx`
Changed:
- `src/config/nav.ts` (entry after Items, icon `Combine`, caps `menuCategoriesRead`)
- `src/lib/prefetch/menu.ts` (`"/menu/combined": prefetchCombinedCategories`)
- `src/lib/prefetch/keys-match.test.tsx` (two SAMPLE rows for `/menu/combined`)
- `src/features/menu/category-image-field.tsx` (only `export` added to `CategoryImageLibrary`, reused by the dialog)
- `src/i18n/locales/en.json`, `ar.json` (`nav.combinedCategories`, `menu.combined.*`; AR has all six plural forms; no em dashes)
- `src/routeTree.gen.ts` (generated)

### Test commands actually run, with counts
All from `/home/apex/work/combined-cats/MadarDashboard`.
- `timeout 900 npx tsc --noEmit` → clean (rc 0). Last run on the state of `7a4ddb42` + the keys-match edit; NOT re-run after the
  one-line change in `488fa7b1`.
- `timeout 400 npx vitest run src/features/menu/combined` → 4 files, 82 passed, 0 failed (rule 34, page 22, dialog 14, public 12).
  Run before the one-line change in `488fa7b1`; the dialog test was not re-run after it.
- `timeout 600 npx vitest run src/i18n` → 6 files, 32 passed (run AFTER the one-line change; before it, 1 failed:
  `menu.combined.itemCount` had no Arabic entry when asked without a count, which is what `488fa7b1` fixes).
- `timeout 600 npx vitest run src/i18n src/config src/lib/route-prefetch.test.ts src/features/menu/category-image-field.test.tsx
  src/features/menu/category-reorder-list.test.tsx src/components/ui/toast/no-direct-toasts.test.ts src/lib/no-device-zone.test.ts`
  → 12 files, 311 passed, 1 failed (that same locales gap, fixed since).
- `timeout 600 npx vitest run src/lib/route-prefetch.test.ts src/config` → 2 files, 249 passed.
- `timeout 900 npx vitest run src/lib/prefetch/keys-match.test.tsx` → 23 tests, 22 passed, 1 failed, twice the same way. Both
  `/menu/combined` rows pass. The failure is `/menu/items/$itemId`: `Denied ID …/ClaudeProjects/MadarDashboard/node_modules/
  @lottiefiles/dotlottie-web/dist/dotlottie-player.wasm?url`, i.e. vite refuses a file outside this worktree because
  `node_modules` is a symlink to another checkout. Not shown to be pre-existing (not run on a clean tree), but the error names
  the Menu Studio's lottie asset, not this feature. Expect it green on a checkout with a real `node_modules`.
- `timeout 600 npx eslint src/features/menu/combined --max-warnings 0` → clean (after the lint fix; before the test files' last edits
  it was also run on the folder with the tests: clean). `node scripts/motion-check.mjs` → clean (run once, early).

### NOT run
- The whole `npx vitest run` (never).
- `npm run lint` as a whole (only eslint on the feature folder + the touched files early on, and motion-check once).
- tsc + `combined-dialog.test.tsx` after the last one-line change.
- `scripts/check-shared-vectors.sh`, any build, any browser walk (by design: the lead walks it).
Next agent: run `timeout 900 npx tsc --noEmit`, `timeout 400 npx vitest run src/features/menu/combined src/i18n src/config src/lib/prefetch
src/lib/route-prefetch.test.ts`, `timeout 600 npm run lint`, then `timeout 1500 npx vitest run` once; if green, the state of
`488fa7b1` is final as it stands (add an empty-diff-free follow-up commit only if something needs fixing).

### data-testids (for the walk)
Page: `combined-categories-page` (root, with `data-scope="organisation|branch"`), `combined-add` (header add button, both scopes),
`combined-add-empty` (the empty state's add button), `combined-loading`.
Lists: `combined-org-list` (All branches), `combined-from-organisation` / `combined-branch-org-list` (branch: the organisation's),
`combined-own` / `combined-branch-own-list` (branch: its own).
Rows: `combined-row-{id}` (branch org rows also carry `data-hidden`), `combined-name-{id}`, `combined-till-line-{id}`,
`combined-not-shown-{id}` (badge), `combined-hidden-count-{id}`, `combined-move-up-{id}`, `combined-move-down-{id}`,
`combined-edit-{id}`, `combined-delete-{id}`, `combined-show-switch-{id}` (per-branch show/hide), `combined-picture-monogram`.
Dialog: `combined-dialog`, `combined-field-name`, `combined-field-name-ar`, `combined-field-members` (chosen, ordered),
`combined-member-{categoryId}`, `combined-member-move-up-{categoryId}`, `combined-member-move-down-{categoryId}`,
`combined-member-remove-{categoryId}`, `combined-field-addable`, `combined-member-add-{categoryId}`, `combined-picture-state`,
`combined-picture-choose`, `combined-picture-automatic`, `combined-preview`, `combined-preview-name`,
`combined-preview-section-{categoryId}`, `combined-preview-empty`, `combined-save`.
The catalogue grid in the dialog is the existing `CategoryImageLibrary` (options are `role="option"` named by the kind).

### Open decisions (the owner might want them differently)
1. The dialog requires at least one member category ("Pick at least one category"); the server accepts none.
2. Write gating: All branches uses `useAuthz()`; a branch uses `useAuthzAt(branchId)` (what the person holds AT that branch), so the
   write controls appear once `/authz/me?branch_id=` answers. The prefetch warms that read too.
3. The till preview and the "not shown" badge use the org's items (`GET /menu-items?org_id=`: active, not deleted), as the brief says.
   A branch's own availability overrides are not passed (`available`), so an item switched off at one branch still counts there.
4. A row the till does not show has no name from the rule (`combined_shown` leaves it out), so its name falls back to the repo's
   `getTranslatedName`. Every shown one uses the rule's name.
5. The branch view's "nothing to sell" badge for the organisation's rows is asked of the organisation's till (`combined_shown(all, null)`),
   so a row the branch hides still says what it would open rather than "not shown".
6. "From the organisation" vs "Only at this branch" is split by the rule's contract (the organisation's first: as many rows as
   `combined_listed(all, null)` holds), not by a TypeScript filter on `branch_id`.
7. Editing sends `name_translations` as `{ ar }` or `{}` (so an emptied Arabic name is cleared; the server re-adds `en`); any other
   language stored there would be dropped. Creating sends `{ ar }` or nothing, as the category dialog does.
8. Rewards by Madar (`src/rewards-app`) reaches `features/menu/combined/queries.ts` through the shared prefetch registry, like every
   other dashboard route's reads; the guard test allows exactly that file there. Order, loyalty, reservations and `shared/` reach nothing.
9. No vendored vector copy: `rule.test.ts` reads madar-shared's `combined_category_vectors.json` from the sibling checkout (or
   `MADAR_SHARED_DIR`) and skips those 27 cases where it is absent; a hand-written case always runs.
10. Arabic uses "قسم مجمّع / أقسام مجمّعة" for the combined category and the app's existing "فئة" for a real category.

### Traps
- `src/lib/rules/wasm/full/madar_web.d.ts` names `Section`, `Picture`, `PictureSource`, `EntryKind` that it never declares (the
  declared names are `CombinedSection`, `CombinedPicture`, `CombinedPictureSource`); with skipLibCheck they are `any`. `rule.ts`
  types the answers itself. This is a madar-shared (tsify) naming bug for the lead.
- vitest merges `vite.config.ts`, so any vitest run regenerates `src/routeTree.gen.ts` (commit it on its own).
- `node_modules` is a symlink: the lottie `?url` import is refused by vite (see keys-match above). Never `npm ci` here.
- `Page` does not forward `data-testid`: the root testid is on a wrapper div inside it.
- A `t()` call with a count must write `count: n` (not the shorthand `count`), or `src/i18n/locales.test.ts` asks for a
  non-plural Arabic entry.
- Another agent's vitest was running in `/home/apex/work/pagination/MadarDashboard` at hand-off: not this feature's, left alone.

## Appendix: the brief the web screen was built from (verbatim, Linux-box paths; its "do not commit" line was overridden)

## Brief: web dashboard screen for POS combined categories

You are building ONE screen in the Madar web dashboard (React 19 + Vite + TanStack Router), in an existing git worktree. Another engineer (the lead) owns the backend, the shared rule crate and the POS; do not touch other repos. Work only in `/home/apex/work/combined-cats/MadarDashboard` (branch `feat/combined-categories`). **Do not commit, push, tag, or run git commands that change history. Do not run `npm install`/`npm ci`** (node_modules is a symlink to another checkout; never write into it beyond normal vite/vitest caches). The disk is nearly full: create no large files, no extra copies, and delete `dist/` if a build creates it.

Read first: `/home/apex/work/combined-cats/MadarDashboard/CLAUDE.md` (house rules: i18n EN+AR, toasts, forms with Zod + React Hook Form, design tokens, motion, tests), then the files named below.

### The feature (owner's decisions, 2026-12-04; do not reopen)
A **combined category** is a selling shortcut that shows **only on the POS**: one extra entry of the till's category row ("Drinks") that opens all the items of several real categories (Hot coffee, Iced coffee, Tea), laid out category by category under a heading per category. The real categories stay. A category may be in several combined categories. Combined categories come first in the till's row, in an order the manager sets. Setup is **org-wide with a per-branch override**: a branch can (a) hide one of the organisation's combined categories on its tills and (b) have combined categories of its own. Nothing customer-facing (public menu, ordering, shop sites), the kitchen, receipts or reports ever shows one.

### The API (already built; the client is generated)
Generated hooks/types are in `src/data/api/generated/` (already regenerated by the lead with orval: do not regenerate, never hand-edit). Find them with `grep -n "CombinedCategor" src/data/api/generated/api.ts src/data/api/generated/models/index.ts`. Endpoints:
- `GET /combined-categories?org_id=` → `CombinedCategory[]`: every combined category of the org, the organisation's (`branch_id: null`) and each branch's own. Fields: `id, org_id, branch_id, name, name_translations, display_order, image_catalog_key, category_ids (ordered members), hidden_branch_ids, created_at, updated_at`.
- `POST /combined-categories` `{org_id, branch_id?, name, name_translations?, category_ids, image_catalog_key?}` → 201.
- `PATCH /combined-categories/{id}` `{name?, name_translations?, category_ids? (whole list, replaces), image_catalog_key? (string picks, null = automatic)}`.
- `DELETE /combined-categories/{id}` → 204.
- `PUT /combined-categories/order` `{org_id, branch_id?, ordered_ids}`: every combined category of that scope exactly once (branch_id omitted = the organisation's; set = that branch's own). Answers the whole org list.
- `PUT /combined-categories/{id}/hidden-branches/{branch_id}` hides an organisation's one at that branch; `DELETE` shows it again. Both answer the `CombinedCategory`. 422 `COMBINED_CATEGORY_NOT_ORG_WIDE` for a branch's own.
- Refusals (422, `code`): `COMBINED_CATEGORY_NAME`, `COMBINED_CATEGORY_UNKNOWN_CATEGORY`, `COMBINED_CATEGORY_TOO_MANY`, `CATEGORY_IMAGE_UNKNOWN_KEY`. Use `getErrorMessage` / `toast.apiError`.
- Capabilities (server-enforced): read `Cap.menuCategoriesRead`; create `Cap.menuCategoriesCreate`; edit, reorder, hide/show `Cap.menuCategoriesEdit`; delete `Cap.menuCategoriesDelete`. A branch's own and a hide also need access to that branch. Not plan-gated.

### The rule lives in madar-shared: call it, never re-implement it
`src/lib/rules` exposes the shared Rust rules through wasm (`import { rules } from "@/lib/rules"`). The lead has put a locally built wasm with the new exports in `src/lib/rules/wasm/` for development (**those wasm files and their `.source.json` must never be committed; leave them alone**). New exports (see `src/lib/rules/wasm/full/madar_web.d.ts`):
- `rules.combined_listed(all: CombinedCategoryIn[], branch: string | null, locale): CombinedListed[]` → `{index, hidden}[]`, the list a manager sees, **in order**: `branch = null` → the organisation's only; a branch id → the organisation's (each flagged `hidden` when that branch hides it) then that branch's own. Read back with `listed.map(l => all[l.index])`.
- `rules.combined_shown(all, branch | null, categories: CombinedMenuCategory[], items: CombinedMenuItem[], locale): CombinedShown[]` → what a till of that branch shows, in order: `{id, name, sections: [{category_id, name, item_ids}], picture: {source, catalog_key, category_id}}`. A member category that is off/deleted or has no item to sell is left out; a combined category with nothing to sell is not in the answer at all.
- `rules.category_row(shown, categoryIds)` → the till's row (combined first, then the real categories).
Pass the API's arrays as they are (extra fields are ignored). For `categories`, add `has_picture: c.resolved_image?.source !== "none"` (so the rule can fall back to a member's picture). Items: the org's menu items as the menu page loads them (`id, category_id, is_active, deleted_at`).
All ordering, the per-branch list, the hidden flag, the "on the till" preview, the "not shown: nothing to sell" state and the resolved name MUST come from these calls. Do not sort or filter combined categories in TypeScript. The pattern to copy for a wasm-backed helper is `src/features/public-ordering/menu-order.ts`.

### What to build
1. **Route** `/menu/combined` (`src/routes/_app/menu/combined.tsx`, plus the generated route tree as this repo regenerates it) rendering a new page in a new feature folder `src/features/menu/combined/`.
2. **Nav**: one entry in `src/config/nav.ts` under Menu, right after Items: `{ caps: [Cap.menuCategoriesRead], module: "pos", to: "/menu/combined", labelKey: "nav.combinedCategories", fallback: "Combined categories", icon: <a fitting lucide icon> }`. Follow whatever the repo requires for a new route (prefetch map in `src/lib/prefetch/menu.ts`, route-walk / nav tests, command palette): run the existing tests to find out.
3. **The page**, following the dashboard's page pattern (look at `src/features/menu/menu-items-page.tsx`, `category-reorder-list.tsx`, `category-dialog.tsx`, `category-picture.tsx`, `category-image-field.tsx`, the groups page under `src/features/menu/groups/`):
   - A short explanation under the title: it is a POS shortcut; it shows only on the POS; the menu, receipts and reports do not change.
   - **Scope from the dashboard's own branch scope** (`useScope`, the shell's branch picker; see how the Pricing & Availability page reads it). "All branches" = the organisation's setup. A branch = that branch's setup.
   - **Organisation setup**: the organisation's combined categories in the rule's order, reorderable (drag and the up/down buttons, optimistic, same UX as `CategoryReorderList`, persisting with `PUT /combined-categories/order`). Each row: its picture (catalogue art when `picture.catalog_key`, via the existing `CategoryPicture`/art helpers; else a member category's picture or the monogram), its name (for the reader's language), its member categories in order as small chips, an "on the till" line from `combined_shown` ("12 items in 3 categories"), a clear badge when the till will NOT show it (nothing to sell: no members, members off/deleted, or no active items), and how many branches hide it. Actions: Edit, Delete (confirm dialog). "Add combined category" button. Empty state with the explanation and the add button.
   - **Branch setup** (a branch is selected): two sections. (a) "From the organisation": each of the organisation's combined categories with a switch "Show on this branch's tills" (off → `PUT …/hidden-branches/{branch}`; on → `DELETE`), read-only otherwise, with a hint that they are edited under All branches. (b) "Only at this branch": the branch's own, with add / edit / delete / reorder exactly as the organisation list (create with `branch_id`, reorder with `branch_id`). State that on the till the organisation's come first, then the branch's own.
   - **Add / edit dialog** (Zod + React Hook Form): name (required, ≤ 80), Arabic name (optional; follow what `category-dialog.tsx` does with `name_translations`), member categories: pick from the org's categories and order them (the order is the order on the till; show inactive categories as such), picture: "Automatic" or a pick from the catalogue (`GET /category-images`, as `category-image-field.tsx` does; send `image_catalog_key`, `null` for automatic). Show a small live preview of what the till will open (sections with headings and item counts) from `rules.combined_shown` over the form's current values.
   - Capability gating of the write controls with the repo's existing gate components/hooks (as other menu pages do for `menu.categories.*`).
   - After every mutation invalidate the list query (and nothing customer-facing).
   - Loading, empty and error states; RTL; EN and AR strings in `src/i18n/locales/en.json` and `ar.json` (Modern Standard Arabic; "combined category" = "قسم مجمّع", plural "أقسام مجمّعة"). No em dashes in UI copy; plain words.
4. **Tests** (vitest + Testing Library, co-located, the repo's conventions; look at `menu-items-page.test.tsx`, `category-reorder-list.test.tsx`, `category-image-field.test.tsx` for how hooks/requests are mocked; do not mock the toast module):
   - the organisation list is in the rule's order and shows the "not shown on the till" badge for one with nothing to sell;
   - creating sends the right body (org-wide and branch's own); editing sends the whole ordered member list; picture null vs key;
   - reorder sends every id of the scope once;
   - the branch view: hide and show call the right endpoints; the branch's own list is separate; another branch's own never appears;
   - a helper test that runs the page's rule wrapper against the vendored vectors if practical (the repo keeps vector copies under `src/lib/*_vectors.json` with a `.source.json`; do NOT add a vector copy that the repo's vector check would then require from a tag that does not exist yet: if adding one would break `scripts/check-shared-vectors.sh` or its vitest twin, skip the vector copy and test the wrapper with a small hand-written case);
   - **the public bundles are untouched**: a test (or extend an existing one such as the public-bundle/entry tests) asserting nothing under `src/features/public-ordering`, the order/menu/loyalty public entries, or `shared/` imports the combined feature or calls `combined_*`.
5. **Verify**: `npx tsc --noEmit`, `npm run lint`, and `npx vitest run src/features/menu/combined src/config src/lib/prefetch` (plus any nav/route-walk tests you touched). Then the whole `npx vitest run` once at the end if the machine allows (it is heavily loaded; a timeout is not a failure of your code: re-run that file alone once).

### Report back
List every file you created or changed, the test commands you ran with pass/fail counts, anything you could not verify, and any decision you made that the owner might want differently. Do not paste large code.
