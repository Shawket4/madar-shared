# madar-shared

Pure, I/O-free Rust logic that the Madar backend
([MadarRust](https://github.com/Shawket4/MadarRust)) and the Rust cores
([madar/rust-core](https://github.com/Shawket4/madar): madar-core behind the
POS, the staff app and the dashboard app) must both run, and must never
disagree on.

Before this repo existed each rule lived twice, kept in step by a vendored copy
or by test-vector JSON files copied between the repos by hand. Now there is one
copy, its vectors are its own tests, and both consumers pin the same tag.

## What lives here

| Crate | What it holds |
|---|---|
| `madar-authz` | The permission decision library: the capability registry (generated from `authz/spec/capabilities.toml`), `resolve`, `decide`, the anti-escalation guard, the signed-snapshot binding; the void facts (`acts::void_facts`: own = the order's teller, age in whole minutes) and the offline PIN verify (`pin`, argon2id, with one shared PHC test string). |
| `madar-money` | Money: the tax engine and the sale-channel rule, the refund tax/service split, the staff pool decision, the staff-comp rule, the loyalty reward cover, POS-metrics `average_ticket`; a line's total, and the storefront cart's lines and subtotal (`line`, `cart_vectors.json`); bill assembly — staff comp, reward, discount, tax — over the lines or a subtotal a till stated (`price_bill`, `price_bill_on`, `price_subtotal`), a stored discount rule (`rule_of`), a table bill's preview, the tender / change / split rules (`bill`); the discount act a sale asks for, its basis points and figures (`discount`); a waste's value and which waste inputs may be recorded (`waste`); recipe cost — a line's cost, a recipe's total (complete or partial), the margin and the food-cost band (`cost`, pinned by `cost_vectors.json`); the one proportional allocator, whose shares sum to the amount exactly (`alloc::split`: a combo's price over its parts, a deal's discount over a chunk's units); who's serving, split across the items of a sale (`serve`, pinned by `serve_vectors.json`): what a person's units are worth, each order figure and the tip given out over the people exactly, the lead person, the till's strict check and the server's lenient repair, a refund's part by person. |
| `madar-till` | A till's drawer and Z report as a fold over rows (`report`), the drawer carryover picker (`carryover`), close reconciliation — `plan_lines`, `rollup_status`, the codes (`reconcile`). Both sides run the fold over rows they load (the backend since v0.4.0), pinned by the till vectors. "By person" credits a sale split across people to each of them by their own part (`Sale.shares`). |
| `madar-flow` | The order flow (paid, preparing, ready, handed over): the fold over a unit's events (`flow`), what a kitchen ticket and an online order's steps mean in its words (`map`), the late rule (`late`), the speed report's figures (`speed`) and the ids a till derives offline (`ids`). Pinned by the flow, online, late and speed vectors. |
| `madar-units` | Inventory units (`g`, `kg`, `ml`, `l`, `pcs`), their families and conversion, with the density bridge; a recipe line's stored quantity (yield and density, `recipe_base_qty`) and the usable amount it stands for (`usable_qty`), pinned by `recipe_qty_vectors.json`; the recipe editors' size scaling (`scale_qty`), pinned by `scale_vectors.json`. |
| `madar-ids` | The canonical phone (also pinned for the backend's SQL `phone_canonical`), order-ref formats and reading a device code back out of one, the member card token. |
| `madar-time` | Time-zone and business-day rules: the default zone and IANA-only zone parsing, an instant on a zone's wall clock (offset, RFC 3339, minutes of day), wall time to instant (DST gap and repeat rules), week start, business date, the `YYMMDD` stamp, local day bounds, and `testing` helpers so no test writes a fixed offset. |
| `madar-sync` | `/sync/pull` type lists and ledger classification, the R-checksum, the kitchen UUIDv5 ids; the `/sync/replay` envelopes (`replay`) and the current release's envelope fixture. |
| `madar-catalog` | How a sale line is priced from the catalogue — the size price (a size's branch price, else its catalogue price while active, else the branch's item price, else the lowest active size), each option (a swap charged as the difference over the recipe's own choice, floored at 0, one per swap family; an add-on at its price) and the optional fields offered on the size — and, since v0.5.2, how an additive option's line follows the drink's own choice (an extra shot on a decaf latte is a decaf shot; `follow`, pinned by the hand-computed `follow_vectors.json`) — over a `CatalogView` the backend loads from SQL and the POS core builds from the feed rows' `pricing` (`feed`). The server's rule; pinned by `catalog_vectors.json`, which the backend generates. Also the staff comp's input built from the same view — the sizes and the required non-swap groups a staff drink's base is judged on (`staff`, pinned by `staff_input_vectors.json`). Since v0.5, the combos module: a combo line's parts and the split of its price (`combo::quote`), its availability on a channel at a branch and the org/branch channel switches (`combo`); deal rules over a cart — the till's suggestions, QR/online auto-apply and the pricing of an application (`deal`); and the optional weekday/time/date windows of both (`sale_window`); what a pick adds to a combo from the public menu's choice (`combo::choice_extra`, `combo_menu_vectors.json`). Since v0.7.2, the order a menu's categories are shown in — the POS's rule: `display_order`, then the name the reader sees (`order::resolve_name`), by code point, then `id` (`order`, pinned by the hand-computed `menu_order_vectors.json`); the POS core, the public menu and the customer pages all run it; and, since v0.20, the order the menu's items are shown in — by the place of the item's category under that rule, then the name the reader sees, by code point, then `id`, an item whose category holds no place (none, deleted, switched off) last (`order::item_order`, `order::cmp_item`, the same vectors file): the server lists items in it as an English reader sees them, and the POS core, both dashboards and the customer pages run it for the reader's own language. Pinned by the hand-computed `combo_vectors.json`, `deal_vectors.json` and `sale_window_vectors.json`. Since v0.17, a menu category's picture (`category_image`): the built-in catalogue of category kinds with their art (`art/category/*.svg`, embedded), the match of a category's English and Arabic names or its items against it, and the order a picture is resolved in (the shop's pick, its upload, the match, an item's picture, nothing); the backend resolves with it and the POS core draws its art. Pinned by the hand-written `category_image_vectors.json`. Since v0.20, combined categories (`combined`), the POS's selling shortcut: which ones a branch's tills are offered (the organisation's, minus the ones the branch hides, plus its own), their order, what each contains under a heading per member category, when one is hidden, its picture, and where they stand in the till's category row (first); the backend, the POS core and both dashboards run it, and the customer pages never do. Pinned by the hand-computed `combined_category_vectors.json`. |
| `madar-dawam` | Dawam (staff attendance): the geofence (distance, effective radius), the pay-period window, the offline stamp's type (with its OpenAPI schema behind the `utoipa` feature) and the signed anchor's format (the HMAC stays on the server). |
| `madar-inventory` | Warehouses and stock transfers (MadarRust `WAREHOUSE_DESIGN.md`): the transfer lifecycle — which side takes which action in which status, the capability it needs, the status it leads to (`transfer::step`) — the receive check for one line (short / exact / over, an over-receive needs a note), how much a warehouse should send a branch (`replenish::suggest`), and the API bodies (`api`, OpenAPI schemas behind `utoipa`). Quantities compared in whole thousandths. Pinned by `inventory_vectors.json`. Purchase-order money — line and unit costs, a delivery's cost pro rata, the order estimate (`purchase`, `purchase_vectors.json`) — and the stock-count variance flag (`count`, `count_vectors.json`). |
| `madar-loyalty` | Which rewards a sale may take: `plan` — strict on the server (the first refusal), trimming on the till (the first trim named) — and the lines a refused replay keeps (`replay_lines`). Pinned by `loyalty_plan_vectors.json`. What a member's card shows for a balance — rewards earned, progress to the next, what it still needs, the stamps (`card`, the server's rule, `loyalty_card_vectors.json`). The planner across a card's stamp tracks (`tracks::plan_tracks`, one shared cap, `loyalty_tracks_vectors.json`). Which line may take the birthday gift (`gift::plan_gift`, `gift_eligible`, `loyalty_gift_vectors.json`). When a sale's points may still be added (`award::window_check`, `window_open`, `loyalty_award_vectors.json`). |
| `madar-plan` | What a plan (Free, Paid) allows, defined once (`authz/spec/plans.toml`, FREEMIUM_SPEC_2026-10-11.md): the plan's features, limits and realtime (`entitlements`), the capability ceiling and its intersection with a person's effective set (`ceiling`, `apply`; core capabilities always survive), the branch and device limits as refusals worded in English and Arabic (`may_add_branch`, `may_activate`, `Refusal`), the till each branch keeps when a paid organisation drops to Free (`downgrade_keeps`) and the realtime topics per role, none on Free (`realtime_topics`, moved from madar-core's `topics_for_role`). Tables generated by `authz-gen`; pinned by `plan_vectors.json`. |
| `madar-menu` | A whole menu as one value for the self-serve import (Madar `MENU_IMPORT_PLAN.md`): `BulkMenu`, what a client sends to the backend's `POST /menu/bulk`, and `validate`, the checks the server runs before writing it (refs resolve, no duplicates by trimmed case-folded name, limits that can be met, prices and counts within `LIMITS`). Behind the off-by-default `foodics` feature (the `csv` crate; the backend never turns it on): `foodics::parse`, a Foodics console export (files known by header) read into a `BulkMenu` with a warning per skipped or changed row; the mapping of madar-admin's `import-foodics-menu.sql` additive mode, its quiet faults fixed. Pinned by `menu_import_vectors.json` (inputs hand-written, answers generated and reviewed). |
| `madar-card` | The Rewards by Madar card as data: stamp tracks (1–4; track 1 the programme's card, tracks 2–4 bound to menu items or counter-only) and their arithmetic (`tracks`), the card-design schema on a 12×6 grid with templates and the checks that keep a design renderable (`design`, `grid`, `templates`, `validate`), the strip as SVG for both renderers (`render`), the passes' stepper (`text`), a dashboard message's audience and limits (`audience`, `message`). Pinned by `card_design_vectors.json`, `card_rules_vectors.json`. |
| `madar-paging` | How a paged list in the two dashboards pages (owner, 2026-12-04): the rows-per-page choices (10, 25, 50, 100, 200; default 25) and normalising a stored or requested size (`normalize_size`), the page count and the clamp of a page into range (`page_count`, `clamp_page`), the page that keeps the first visible row when the size changes (`page_after_resize`), the numbered window with gaps (`window`), the range label's numbers and the handling of an empty list and of an unknown total (`view`), and what a typed "go to page" means (`go_to`: a whole number is clamped, anything else rejected). Also the size from which an export is large and is confirmed first (`is_large_export`, `LARGE_EXPORT_ROWS`). Run by the web dashboard through `madar-web` (`full`) and by the Flutter dashboard through its bridge; neither the backend nor the POS reads it. Pinned by the hand-computed `paging_vectors.json`. |
| `madar-web` | No rule of its own: the crates above built to WebAssembly for the browser, as two packages (`full` for the web dashboard, `public` for the customer pages). See [The browser packages](#the-browser-packages-webassembly). |

Plus `authz/gen` (`authz-gen`), the generator for the permission registry and the plan tables.

**Rules for every crate**

- No I/O: no sqlx, no reqwest, no tokio, no clock, no randomness. Callers own
  persistence and time and pass them in.
- A move into this repo never changes a result. Old tablets in the field keep
  their embedded copy of a rule, so the vectors a rule is pinned by stay
  byte-identical across the move.
- Vector files live in the crate that owns the rule (`crates/*/vectors/`) and
  are that crate's tests. A consumer test that needs them (a SQL function, the
  core's bill assembly) reads the same bytes through the crate's `vectors`
  module — never a copy.

## Consuming it

```toml
madar-authz = { git = "https://github.com/Shawket4/madar-shared", tag = "v0.5.0" }
madar-money = { git = "https://github.com/Shawket4/madar-shared", tag = "v0.5.0" }
madar-till  = { git = "https://github.com/Shawket4/madar-shared", tag = "v0.5.0" }
madar-units = { git = "https://github.com/Shawket4/madar-shared", tag = "v0.5.0" }
madar-ids   = { git = "https://github.com/Shawket4/madar-shared", tag = "v0.5.0" }
madar-time  = { git = "https://github.com/Shawket4/madar-shared", tag = "v0.5.0" }
madar-sync  = { git = "https://github.com/Shawket4/madar-shared", tag = "v0.5.0" }
madar-dawam = { git = "https://github.com/Shawket4/madar-shared", tag = "v0.5.0" }
madar-catalog = { git = "https://github.com/Shawket4/madar-shared", tag = "v0.5.0" }
madar-loyalty = { git = "https://github.com/Shawket4/madar-shared", tag = "v0.5.0" }
madar-inventory = { git = "https://github.com/Shawket4/madar-shared", tag = "v0.6.0" }
madar-plan = { git = "https://github.com/Shawket4/madar-shared", tag = "v0.8.0" }
```

Every release is listed in [CHANGELOG.md](CHANGELOG.md).

All crates share one version and are released together under one tag.

## Releasing

1. Land the change on `main` here; CI (`.github/workflows/ci.yml`) must be green.
2. Bump `version` in the root `Cargo.toml` (`[workspace.package]`) and tag
   `vX.Y.Z` on that commit; push the tag.
3. Bump the tag in **both** consumers, one PR each:
   - MadarRust: `Cargo.toml`, then `cargo update -p madar-authz` (one crate
     updates every crate from the same repo).
   - madar: `rust-core/crates/madar-core/Cargo.toml`, then
     `cargo update -p madar-authz` in `rust-core/`.

A rule change that changes results is a deliberate, versioned event: the tag
bump is where both sides adopt it together.

## The browser packages (WebAssembly)

`crates/madar-web` builds the rules for the browser, so the web dashboard and
the customer pages run the same Rust as the backend and the POS core instead of
TypeScript copies. It is thin bindings only: each export is one call into a
crate above.

| Package | For | Exports |
|---|---|---|
| `public` | the customer pages: ordering, menu, loyalty, reservations | catalog `unit_price`, `price_options`, `price_line`, `option_charge`, `combo_quote`, `combo_choice_extra`, `category_order`, `item_order`; money `bill_discount`, `cart_line_unit`, `cart_line_total`, `cart_subtotal`, `combo_extras`; loyalty `loyalty_card`, `loyalty_stamps`; plan `entitlements`; ids `phone_canonical`; time `business_date` |
| `full` | the web dashboard | everything in `public`, and: time `day_bounds`, `week_start`, `local_parts`, `local_instant`; Dawam `pay_period`, `rates`, `first_pay`, `select_late_tier`, `late_deduction_piastres`, `absence_deduction_piastres`; units `unit_spec`, `units_of`, `convert`, `convert_with_density`, `recipe_base_qty`, `usable_qty`, `scale_qty`; money `average_ticket`, `line_cost`, `recipe_cost`, `margin`, `food_cost_band`; till `till_plan_lines`; inventory `transfer_step`, `check_receive_line`, `replenish_suggest`, `quantity_dec`, `quantity_milli`, `delivery_cost`, `estimate_line_total`, `unit_cost_from_total`, `is_variance_flagged`; catalog `combo_choice_for` |
| `card` | the web dashboard's Rewards pages, loaded when one opens (`madar_card.js`) | card `card_rules`, `card_templates`, `card_default`, `card_validate`, `card_first_free`, `card_layout`, `card_svg`, `tracks_validate`, `track_card`, `card_stepper`, `card_stamp_unit`, `audience_validate`, `message_validate`, `message_line_for` |
| `menu` | the web dashboard's menu import, loaded when its dialog opens (`madar_menu.js`, its own name so a preload of `madar_web_bg` never fetches it) | menu `foodics_parse`, `bulk_validate`, `replace_sentence`, `confirms_replace` |

The customer pages compute no sale-window rule (the server answers it), so
`public` carries none. Neither boot package carries the menu import (madar-menu
and `csv` are in `menu` only; the vector test checks `public` and `full` export
none of it); the loyalty pages get the card's figures and stamps, the
manage-booking page the business date.

**The boundary.** Each package's `madar_web.d.ts` types every call; its
interfaces are generated from the crates' own structs (`tsify`, behind each
crate's off-by-default `tsify` feature).

- Objects cross as plain JS objects (serde-wasm-bindgen), in the API's JSON
  shape: field names as the crates serialise them, a missing value `null`.
- A refusal the crate models is **returned**, so the result is a union:
  `unit_price(item, size)` is `number | PriceError` (`{ error: "no_priced_size" }`),
  `combo_quote` is `ComboQuote | ComboRefusal` (`{ refusal: … }`),
  `convert` is `number | UnitRefusal` (`{ error: <the server's message> }`).
  Input that is not what the type says (a wrong shape, `12.5` piastres, an
  unknown time zone, a malformed date) **throws** an `Error`.
- Piastres and counts are JS numbers and must be whole (and within 2^53).
- Decimals the dashboard holds as numbers (working days, a rung's value) are
  read as the decimal they print as (`0.35` is 0.35); a non-finite one throws.
- Instants are epoch milliseconds (`Date.now()`, `Date.parse(iso)`), never
  text; `day_bounds` answers `[startMs, endMs]`. Calendar dates are
  `YYYY-MM-DD` strings.
- Time zones: `full` bundles every IANA zone (the backend accepts all of
  them); `public` Cairo, MENA and the US, plus UTC (`scripts/tz-filter.txt`),
  and any other zone throws there.

**Building.** `scripts/build-wasm.sh` writes `dist/public/` and `dist/full/`
(`madar_web_bg.wasm`, the `--target web` glue `madar_web.js`, `madar_web.d.ts`)
and `dist/SHA256SUMS`. The recipe, each step measured (SHARED_RULES_PLAN.md
Step 3): the pinned nightly (`nightly-2026-06-16`, rustc `01dfd7924`, checked by
commit) with `-Z build-std=std,panic_abort -Z build-std-features=optimize_for_size`
and `-Cpanic=immediate-abort`; the `wasm` profile (opt-level `z`, fat LTO, one
codegen unit; native builds never use it); madar-time's zone table cut to the zone filter in `public` only;
`wasm-bindgen --target web` (CLI 0.2.129, the crate's exact pin); `wasm-opt -Oz
--converge --strip-debug --strip-producers`. Brotli, wasm + glue: `public`
about 76 KB, `full` about 165 KB (every time zone). The crate also builds on stable (`cargo build
-p madar-web --features full --profile wasm --target wasm32-unknown-unknown`,
about 10–17 % larger) should the nightly ever be unavailable.

**Testing.** `node --test node/vectors.test.mjs` (after the build) runs the
vector files the web uses through both packages: the twenty-six files the
dashboard computes from (`full`) and the ten the customer pages do
(`public`). CI's `wasm` job builds, runs them and typechecks the `.d.ts`.

**Consuming.** On each `v*` tag CI attaches `madar-web-public.tar.gz`,
`madar-web-full.tar.gz` and `SHA256SUMS` (both tarballs and every file in
them) to the GitHub release. A consumer pins the tag and the tarball's
sha256, as it pins a vector file:

```sh
tag=v0.7.0
curl -sSfLO https://github.com/Shawket4/madar-shared/releases/download/$tag/madar-web-full.tar.gz
echo "<sha256 recorded with the tag>  madar-web-full.tar.gz" | shasum -a 256 -c
tar xzf madar-web-full.tar.gz -C src/generated/madar-web    # → full/madar_web.js, …
```

```ts
import init, { unit_price } from "@/generated/madar-web/full/madar_web.js";
import wasmUrl from "@/generated/madar-web/full/madar_web_bg.wasm?url"; // Vite

await init({ module_or_path: wasmUrl }); // once, before the first call
const price = unit_price(item, "Large"); // number | PriceError
```

## The permission registry

`authz/spec/capabilities.toml` is the single source of truth. `authz-gen`
writes:

- `crates/madar-authz/src/generated.rs` (Rust: backend + cores),
- `<dashboard>/src/generated/capabilities.ts` with `--dashboard <MadarDashboard checkout>`,
- `<pos>/packages/app_core/lib/src/generated/capabilities.dart` with `--pos <madar checkout>`.

`authz/spec/plans.toml` (the plans: which capability groups each feature
switches, the limits, realtime) is validated against it by the same run: every
group and capability named must exist, no core capability may sit behind a
feature, and every non-core capability must be behind a feature or listed free,
so a new capability can never silently become part of Free. It writes
`crates/madar-plan/src/generated.rs`, `<dashboard>/src/generated/plans.ts` and
`<pos>/packages/app_core/lib/src/generated/plans.dart` beside the files above.

```sh
cargo run -p authz-gen                                                # Rust only
cargo run -p authz-gen -- --dashboard ../MadarDashboard --pos ../madar
cargo run -p authz-gen -- --check [--dashboard ... --pos ...]         # fail on drift
```

A spec change (either file) is: edit the spec, run the generator with both sibling
checkouts, commit here, release a tag, bump the tag in both consumers and
commit the regenerated `.ts`/`.dart` with the bump.

## Regenerating vectors

Each generator writes into its crate's `vectors/` directory:

```sh
MADAR_REGENERATE_TAX_VECTORS=1    cargo test -p madar-money tax::vectors
MADAR_REGENERATE_REWARD_VECTORS=1 cargo test -p madar-money loyalty::vectors
MADAR_REGENERATE_REFUND_VECTORS=1 cargo test -p madar-money refund_split_vectors
MADAR_REGENERATE_NEGATIVE_VECTORS=1 cargo test -p madar-money negative_part_vectors
MADAR_REGENERATE_TIME_VECTORS=1   cargo test -p madar-time day_bound_vectors
MADAR_REGENERATE_LINE_VECTORS=1   cargo test -p madar-money line_total_vectors
MADAR_REGENERATE_BILL_VECTORS=1   cargo test -p madar-money bill_vectors
MADAR_REGENERATE_DISCOUNT_VECTORS=1 cargo test -p madar-money discount_vectors
MADAR_REGENERATE_WASTE_VECTORS=1  cargo test -p madar-money waste_vectors
MADAR_REGENERATE_CARRYOVER_VECTORS=1 cargo test -p madar-till carryover_vectors
MADAR_REGENERATE_UNIT_VECTORS=1   cargo test -p madar-units unit_vectors
MADAR_REGENERATE_ORDER_REF_VECTORS=1 cargo test -p madar-ids order_ref_vectors
MADAR_REGENERATE_MEMBER_VECTORS=1 cargo test -p madar-ids member_vectors
MADAR_REGENERATE_DAWAM_VECTORS=1  cargo test -p madar-dawam dawam_vectors
MADAR_REGENERATE_LOYALTY_PLAN_VECTORS=1 cargo test -p madar-loyalty plan_vectors
MADAR_REGENERATE_MENU_VECTORS=1   cargo test -p madar-menu --features foodics menu_import_vectors   # inputs are the test fixtures; review the diff
MADAR_REGENERATE_CARD_VECTORS=1   cargo test -p madar-card vectors          # inputs hand-written; review the answers
MADAR_REGENERATE_TRACKS_VECTORS=1 cargo test -p madar-loyalty tracks_vectors # inputs hand-written; review the answers
WRITE_PLAN_VECTORS=/tmp/plan.json cargo test -p madar-plan --lib print_vectors -- --ignored   # `ceiling_roles` and `refusals` only; merge by hand
```

Some vectors are produced by a CONSUMER, from its own behaviour, and written
into the madar-shared checkout beside it (or `$MADAR_SHARED_DIR`):

| File | Produced by |
|---|---|
| `madar-money/vectors/pos_metrics_vectors.json` | MadarRust `tests/reports_pos_metrics_tests.rs` (`MADAR_WRITE_POS_METRICS_VECTORS=1`) |
| `madar-till/vectors/till_report_vectors.json`, `till_edge_vectors.json` | MadarRust `tests/tills_report_vectors_tests.rs` (`MADAR_WRITE_TILL_VECTORS=1`) |
| `madar-sync/vectors/replay_current.json` | madar-core `lifecycle_tests::replay_fixture` (`MADAR_WRITE_REPLAY_FIXTURE=1`) |
| `madar-catalog/vectors/staff_input_vectors.json` | MadarRust `tests/staff_pool_input_tests.rs` (`MADAR_WRITE_STAFF_INPUT_VECTORS=1`) |

Hand-computed, and never regenerated (a change is a deliberate edit of the
file, with the working in the case's `why`): `madar-money/vectors/alloc_vectors.json`,
`madar-catalog/vectors/{combo,deal,sale_window}_vectors.json`. The POS core
reads them through `madar_money::vectors::ALLOC` and
`madar_catalog::vectors::{COMBO, DEAL, SALE_WINDOW}`. Also hand-computed, for
the dashboards' copies of the same rules: `madar-money/vectors/cost_vectors.json`
(`madar_money::vectors::COST`), `madar-units/vectors/recipe_qty_vectors.json`
(`madar_units::vectors::RECIPE_QTY`), `madar-inventory/vectors/{purchase,count}_vectors.json`
(`madar_inventory::vectors::{PURCHASE, COUNT}`). And for the customer pages' copies:
`madar-money/vectors/cart_vectors.json` (`madar_money::vectors::CART`),
`madar-catalog/vectors/combo_menu_vectors.json` (`madar_catalog::vectors::COMBO_MENU`),
`madar-catalog/vectors/menu_order_vectors.json` (`madar_catalog::vectors::MENU_ORDER`),
`madar-loyalty/vectors/loyalty_card_vectors.json` (`madar_loyalty::vectors::CARD`). And for the order
flow, run by the backend, the POS core and both dashboards alike:
`madar-flow/vectors/{flow,online,late,speed}_vectors.json`
(`madar_flow::vectors::{FLOW, ONLINE, LATE, SPEED}`).

`madar-ids/vectors/phone_vectors.json` is hand-authored; the dashboard keeps an
identical copy (`src/lib/phone_vectors.json`) for its TypeScript rule, pinned
to this repo's bytes at a tag (`src/lib/phone_vectors.source.json`: its vitest
suite checks the hash and a sibling checkout, its CI fetches the file at the
tag).

## Local links

**The usual way (owner decision, 2026-09-24): opt in with `dev/link.sh`**, and
link only while you are changing a shared crate:

```sh
dev/link.sh on        # every sibling consumer: ../MadarRust, ../madar/rust-core, ../wt-*
dev/link.sh status
dev/link.sh off       # unlink; Cargo.lock goes back to the pinned tag lines
dev/link.sh on ../MadarRust      # or just one checkout
```

`on` writes a marked `.cargo/config.toml` with the `[patch]` into each consumer
(git-ignored through that clone's `info/exclude`, never committed) and
re-resolves; `off` removes it and re-resolves so `Cargo.lock` is clean again.
The same script works on any machine where madar-shared sits beside the
consumer checkouts (e.g. `~/Desktop/Madar` on the Mac). **Unlink before you
commit** a consumer: a linked `Cargo.lock` has local paths, and CI's
`--locked` refuses it.

The details below are what the script does under the hood.

To build a consumer against THIS checkout rather than the tag it pins, cargo's
`[patch]` swaps the git source for local paths. The patch is in
`dev/cargo-patch.toml` (absolute paths for this machine's
`~/ClaudeProjects` layout). Use it per command:

```sh
cd ~/ClaudeProjects/MadarRust          # or madar/rust-core
cargo --config ../madar-shared/dev/cargo-patch.toml test
```

or, for a checkout you always want linked, copy it to that checkout's
`.cargo/config.toml` (untracked).

**Three things to know**

1. **The tag must exist.** cargo still resolves `tag = "vX.Y.Z"` against
   GitHub before it applies a patch, so a tag that is not pushed yet fails with
   "failed to find tag" even with the patch. Push the tag first, or (for a
   release in progress) point cargo at the local checkout for one command
   without touching any global config:
   ```sh
   CARGO_NET_GIT_FETCH_WITH_CLI=true GIT_CONFIG_COUNT=1 \
   GIT_CONFIG_KEY_0=url.file://$HOME/ClaudeProjects/madar-shared.insteadOf \
   GIT_CONFIG_VALUE_0=https://github.com/Shawket4/madar-shared cargo update -p madar-authz
   ```
   (the local repo needs the tag locally; the resulting `Cargo.lock` is exactly
   what the pushed tag gives, as long as the tag points at the same commit).
2. **Never commit a lock built with the patch.** With the patch active cargo
   drops the `source = "git+https://github.com/Shawket4/madar-shared?tag=…"`
   lines from the consumer's `Cargo.lock`. Before committing, build once
   without the patch (or `cargo update -p madar-authz` without it) and check
   `grep -c 'madar-shared?tag=' Cargo.lock` is one per madar-shared crate.
3. **Not in a shared parent directory.** A `[patch]` in
   `~/ClaudeProjects/.cargo/config.toml` applies to every cargo project below
   it, and cargo writes `[[patch.unused]]` into the lockfile of each project
   that does not use madar-shared (and of one that uses only some of the
   crates). Keep it per command or per checkout.
