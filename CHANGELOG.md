# Changelog

Every tag both consumers pin. A release that changes a result on either side
says so here; everything else is a move.

## Unreleased: factory production

### madar-inventory: production math, production API types, vectors (Release D, additive)

**What changes:** two new modules and one vectors file; nothing existing changes.

- `production`: the factory math the backend calls, each rounded once at the leaf, half away from zero:
  `scale`, `extra_cost`, `cost` (`InputCost` -> `CostOutcome`), `minor`, `yield_ratio`, `scrap_rate`,
  `variance`, `factory_need`, `batches`, `check_bom_graph` / `check_bom_graph_map` (`MAX_BOM_DEPTH` = 5),
  stock age with no lots (`oldest_covering`, `expires_on`, `age_state`, `AgeState`), and `PRODUCTION`
  (the vectors file for consumer tests).
- `production_api`: every request and response body of the production endpoints (`ProductionOrder`,
  `ProductionBom`, `FactoryToday`, the reports, ...); `utoipa` behind the existing feature. Update requests
  tell absent from `null` with a double `Option`.
- `vectors/production_vectors.json`: hand-computed cases for every function above.
- `api::BranchKind` gains `Factory` (`"factory"`; owner 2026-12-19: the factory is its own location kind), with
  `sells()` (only `Branch`) and `produces()` (only `Factory`). Code that meant "sells" by `!= Warehouse` tests
  `sells()` instead. A consumer that matches `BranchKind` exhaustively needs the new arm.

## v0.28.0 (2026-12-19): Release D (factory, transfers v2, suppliers and payables, accounting)

Every addition here is opt-in for the server. A Release D module (`factory`, `payables`, `accounting`) or an org rule
switches it on, and the defaults are today's behaviour. One result changes for every org: the reorder fix, below.

### madar-inventory
- **`BranchKind` gains `Factory` (`"factory"`)**, a stock location that never sells. New `BranchKind::sells()`, which is
  true only for `Branch`. Code that tested `!= Warehouse` to mean "sells" now uses it.
- **New `production`:** BOM scaling per batch with leaf rounding, cost and yield (consumed cost ÷ good output plus the
  extra cost per batch), unknown cost, a refusal for zero output, and a depth and cycle check. With JSON vectors.
- **`transfer`:** new `step_for(initiated, status, action)` for request-and-accept in both directions, the transfer price
  (cost-plus as an internal charge only) and the difference outcomes. **`step()` and its vectors are unchanged, so the
  `open` rule is byte-identical.**
- **`replenish`, a result change for everyone (a bug fix):** supplier reorder suggestions now net open purchase orders,
  with drafts counted and shown apart, and stock in transit, and round up to the item's pack. Pressing reorder twice
  gives one order's worth.
- **New `price_list` and `po`:** supplier price-line selection, and a PO line's open quantity (ordered − received +
  to replace).

### madar-payables (new crate)
Quantity to bill, the 3-way match warnings, installments (the last takes the remainder), residuals and status,
oldest-first allocation, aging buckets and the statement's running balance. The ledger export categories are `AP_*`.
With JSON vectors.

### madar-ledger (new crate)
Double-entry posting rules from source documents to journal lines, as pure functions. Also: the chart template
`eg_fnb_v1` (EN and AR), the account mapping, entry deltas (original, adjustment, reversal), the report roll-ups
(trial balance, P&L, balance sheet) and the API types. With JSON vectors.

### madar-authz
- **Capabilities 159–166:** factory, production and `inventory.transfers.approve`.
- **Capabilities 170–180:** purchasing approval, price lists, bills, payments and statements.
- **Capabilities 186–190:** accounting, owner-only by default.
- All of them are in the paid `inventory` feature. There is a new `accounting` capability group.
- The `factory`, `payables` and `accounting` modules are recognised.
- Regenerate with `authz-gen`.

### madar-plan and madar-web
- The plan vectors are regenerated for the new capabilities.
- `madar-web` bundles the changed `madar-plan` and `madar-inventory`. **The web dashboard vendors this tag's release
  packages** (`madar-web-{full,public}.tar.gz`), never a local build.

## v0.27.0 (2026-12-19): Release C.1

### madar-sync: a counter cart sent to the kitchen (from #10, first tagged v0.11.1 on its own branch)

**What changes:** one new replay op and its request; every existing envelope, function and
vector is unchanged. A till's "Send to kitchen" on a counter cart now reaches the server as
`send_cart_to_kitchen` (`madar_sync::replay`), carrying `madar_sync::kitchen::SendCartRequest`:
the cart's key, which the sale will carry, and its lines in the order the till's board
projection numbers them (`derive_kitchen_ticket_id(cart_key)`, `derive_kitchen_item_id`). The
server puts the cart on its kitchen screens (and pushes a closed one); the sale takes the ticket
over. Gated by `orders.create`, an existing capability. Only new tills send it. Its optional
`sent_at` (RFC 3339, the server's clock) ages a send that waited in a queue; one older than the
server's replayed-sale window (30 minutes) does nothing.

- `madar-sync` gains an optional `utoipa` feature (the backend's OpenAPI schemas), as in
  `madar-inventory`.
- `vectors/replay_current.json` gains the op's envelope, regenerated from madar-core.

### madar-money, madar-till, madar-catalog, madar-web: money is i64 (the money widening, breaking)

**What changes:** every whole-piastre figure that was still an `i32` is an `i64`, as the backend's
money columns become `bigint` (owner, 2026-12-19). No result changes for a figure inside the 32-bit
range; counts, points, stamps, minutes and bps stay `i32`.

- `madar-money::staff_comp`: every money field and `group_allowance()` are `i64` (`quantity` and
  `required_min` stay `i32`); the saturating products now saturate at the `i64` limits.
- `madar-money::discount::DiscountFields.discount_amount` is `Option<i64>`.
- `madar-money::caps::till_range(field, piastres) -> Result<i64, OverCap>`: NEW. The same 32-bit
  range check as `stored`, returning the figure wide: what a v0.19-v0.26 till can read stays in its
  range while the cell is `bigint`.
- `madar-till::reconcile`: `Input.declared_amount`, `PlannedLine.system_total/declared_amount` and
  `plan_lines`' closing cash are `i64`; a line's system total still saturates at the 32-bit range
  (it is stored where an old till reads it).
- `madar-catalog::staff::StaffLine.unit_price/optionals_per_unit` are `i64`; `comp_input` no longer
  clamps catalogue prices to `i32`.
- `madar-web`: the till reconcile mirror's money is `i64` (the wasm boundary is unchanged: JS numbers).
- Vectors: no byte changed.

## v0.26.0 (unreleased): Release C

### madar-money: money is `Minor` (M1, S3, breaking)

**What changes:** the whole-piastre figures of `tax`, `bill`, `line`, `serve` and `loyalty::covered_minor` are
the `Minor` newtype (no `+ - * /`, every operation named) instead of a raw `i64`. No behaviour changes: the
arithmetic is the same wherever it stays inside i64, and past it a kernel saturates as before.

- Converted modules: `tax`, `bill`, `line`, `serve`, `loyalty::covered_minor`. `tax::Minor` and `serve::Minor`
  are now `pub use crate::Minor` (the paths keep working; they were `i64` aliases).
- The quantity fields are counts, so they are `i64`, not money: `line::{Addon, LineShape, PickShape,
  ComboShape}.quantity`, `bill::BillLine.reward_units`, and the `quantity` argument of
  `charged_subtotal` / `checked_charged_subtotal`.
- Stays raw: `alloc` (the anneal target compiles it standalone; `Minor::split` is the typed door), `metrics`,
  `cost`, `waste`, `discount`, `staff_comp`, `staff_pool`, `caps`.
- Callers in `madar-web`, `madar-till` and `madar-catalog` convert at the call (`Minor::new(x)` in, `.get()`
  out); their own figures and the wasm exports keep `f64` / `i64`.
- Every vector file is byte-identical; the wire (serde) is identical; the wasm `.d.ts` is identical except four
  `quantity` fields (`Addon`, `LineShape`, `PickShape`, `ComboShape`), which print `number` instead of `Minor`
  (the same TypeScript type).
- New test `tests/vector_roundtrip.rs`: every vector file decoded into its typed structs and encoded again
  equals the file as JSON.

## v0.25.0 (unreleased): Release B

### madar-money: money limits, kernels that never wrap, an additive `Minor` (sweep M2)

**What changes:** a result changes ONLY for an input whose old arithmetic left i64 or i128 (it wrapped
in a release build and panicked in a debug one; every such input needs more than about 4.6e18
piastres). Every existing vector file passes unchanged.

- `alloc::round_half_away` is computed as `q + [r ≥ den − r]` instead of `(2·num + den) div (2·den)`:
  the same answer wherever the old form fitted, and exact for every i128 input. Its spec and the
  weekly proof job are in `verify/round_half_away/` and `.github/workflows/anneal.yml` (not a PR
  gate; the proof is unfinished, so the receipt says `sorry_in_proof`).
- `alloc::split`: today's loop wherever `total · Σweights` fits; past that, the weights are scaled
  down by one power of two first, so the shares still sum to the total and none is negative (it
  used to return a negative share, e.g. `split(i64::MAX, [i64::MAX, i64::MAX])`).
- `metrics::average_ticket` computes in i128 (the result always fits).
- `loyalty::covered_minor` saturates, which makes it exact for every input (`(2^62, 100, 2)` gave
  `i64::MIN`).
- `line`: `charged_subtotal`, `extras_per_unit`, `line_total`, `combo_extras`, `cart_line_unit`,
  `cart_line_total`, `cart_subtotal` saturate at the i64 bounds; each has a `checked_*` twin
  (`Option<i64>`, `None` past i64) for a caller that must refuse instead.
- `bill`: the sums saturate, `change_due` is exact (i128, then the clamp), `legs_cover` with legs
  past i64 is "not covered" with a saturated sum. `tax::compute`'s adds and `round_minor` saturate:
  a figure past i64 used to round to **0** (an impossible bill became a free one).
- New `caps`: `UNIT_PRICE_MAX` 100,000,000 (1,000,000.00 EGP for one unit of anything),
  `LINE_QTY_MAX` 10,000, `ADDON_QTY_MAX` 99 per unit, `STORED_MAX` the most one `integer` money cell
  holds (21,474,836.47 EGP), with `OverCap {field, value, max}` and `unit_price`, `line_qty`,
  `addon_qty`, `stored`. The backend answers 422 `AMOUNT_OUT_OF_RANGE` with these figures; a sale a
  till already rang is booked and flagged `orders.create:amount_over_cap`, never refused for a cap.
- New `Minor`: whole piastres with no arithmetic operators (`checked_*`/`try_*`/`saturating_*`),
  serde-transparent (exactly an `i64` on the wire), optional feature `sqlx` (binds as `bigint`,
  decodes `smallint`/`integer`/`bigint`), deliberately no `utoipa` impl. Additive: nothing uses it
  yet and `tax::Minor` stays the `i64` alias.
- Pinned by `vectors/overflow_vectors.json` (hand-computed) and `tests/overflow.rs` (each kernel
  against its old body, written with checked arithmetic, over 100,000 deterministic inputs).

**Consumers:** no signature changes. Re-pin only. The web re-vendors the release wasm (the binary
changes, the `.d.ts` does not).

### Sweep chores (T9)

**What changes:** nothing a rule answers. Three replay ops join the shared list, the compat helpers
move here from the consumers, and one capability label gets new words.

- **madar-sync.** `drawer_opened` (the till's "Open drawer" record) and `record_discard` (the
  record of a refused op thrown away) join `replay::OPS` and `ReplayOp`. The server has read both
  since the 2026-12-11 till-trust sweep. The approval-carrying variants (`void_order`,
  `settle_open_ticket`, `void_open_ticket`, `void_ticket_line`, `record_discard`) carry the
  optional `device_id` the server reads. `update_customer` (a customer's name or phone edited at
  the till; optional `edit_id`, `branch_id`, `edited_at`) joins them, and `create_customer` carries
  the till's optional `created_at`; all additive. `vectors/replay_current.json` is regenerated from
  the till (madar-core `replay_fixture`).
- **madar-time `compat`.** The chrono helpers both consumers wrote locally during the move:
  `ymd`, `hms`, `utc_ymd_hms`, `wall_instant_once`, `zoned`, `ymds`, `date_vec`, `PathDate`,
  `unix_micros`, `OwnOffset::rfc3339_own`, `api_instant`, `api_ymd`, `serde_text`, `rebase_text`,
  `query_display` and `to_utc`. They have the same answers, pinned by the vectors recorded from
  chrono.
- **madar-time doc.** `local_instant`'s note on booking slots now describes CUST-B1: the slots
  read open and close with `try_wall_instant(Earliest)`.
- **authz.** `delivery.settings.edit` reads "Edit delivery zones, fees and hours, and booking
  settings" (AR "تعديل مناطق التوصيل والرسوم والمواعيد وإعدادات الحجز"). It also guards booking
  settings since CUST-B8. Only the words change: the id, key, tier and defaults stay the same.
  Both spec hashes move.

### Choices: the one document and the one copy of its rules

#### madar-catalog `choice`

**What changes:** a new module, no existing result. `choice::ChoiceDoc` is the JSON a dashboard edits for
a choice group in one request (options, pick rule, amount, prices, stock, the drinks it is on), with
`utoipa` schemas behind the new `utoipa` feature and `tsify` types for the wasm. `choice::check` lists
every problem (50 stable codes, each with its editor step and a field path; blocking first), mirroring the
old dose endpoint's validation. `choice::offers` / `choice::fill` start the milk, beans, extras, sugar
and espresso templates; `choice::preview` gives the till and storefront sheets and sample receipt lines
(written by `dose::line_name`). madar-web exports `choice_check`, `choice_preview`, `choice_templates`.
Pinned by hand-written `vectors/choice_vectors.json`.

## v0.24.0 (2026-12-12): Release A, one rule for a person's name; named stops on the dose dial

### madar-ids: `person_name` (sign-in by name)

**What changes:** a new rule, no existing result. `madar_ids::person_name` holds the form a person's
name is stored in (`tidy`: trimmed, every run of Unicode white space made one space, invisible
direction and zero-width marks dropped, case kept) and the key a person is found by (`key`: `tidy`,
then lower case). The backend's PIN sign-in by name, its per-account throttle key and the till's
offline sign-in compare `key` on BOTH sides; the backend stores new and edited names `tidy`.
Pinned by `vectors/person_name_vectors.json` (trailing, leading and double spaces, NBSP and the
other Unicode spaces, Arabic, mixed case). Fixes the live bug where a stored `"Ali "` could never
sign in by name.

### madar-catalog dose: an optional dose, named stops, an Arabic unit word

**What changes:** a dose rule may now be OPTIONAL and may name STOPS. Every dose made before
(neither set) gives exactly the answers it gave: the dose, charge and format vectors pass
unchanged, and its line still reads `Coffee 9.5 g (standard 7.0 g)`.

- `AmountView.optional` (omitted when false): a line that says nothing about the dose sells
  NONE (no line, not the default; the default is only where the dial opens), and a line that
  dials an amount sells it, ZERO included, as a free line, so "no sugar" reaches the chit.
  `dose::sold` (an `Option`) is the rule; `apply` and `price_options` follow it.
- `AmountView.stops: Vec<DoseStop {label, label_ar, amount}>` (omitted when empty): named
  amounts, in ticks, the EFFECTIVE list for the branch and the item (the server resolves drink >
  branch > group). `dose::fits`, `dose::stops_problem` (inside the range, on the step, named,
  at most 12, no two on one amount), `dose::stop_at`, `dose::stop_label`.
- `dose::line_name(option, rule, size, ticks, lang)`: the whole name of a sold dose, one copy for
  the server's sale line and the till's slip. With stops or optional: `Sugar: Mazboot (1 tsp)`
  on a stop, `Sugar: 1.5 tsp` off one; otherwise today's `written` wording.
- `AmountView.unit_ar` (omitted when absent): the unit's Arabic word ("معلقة"). An Arabic line reads it
  (`dose::unit_in`), in `line_name` and `written` alike; without one the unit word is read in every
  language, as before ("سكر: مظبوط (1 معلقة)").
- `dose::sugar_preset()`: the built-in Egyptian sugar levels ("tsp" / "معلقة") (Sada 0, Ala el-riha 0.5,
  Mazboot 1, Ziyada 2 tsp; 0 to 4 tsp in halves, optional, opening at 0). A preset the
  dashboards offer, never a fallback.
- `dose_vectors.json`: new `optional` and `named` arrays.
- **The wasm changes** (`price_line` sells no line for an untouched optional dose and a free
  line for an asked-for zero): MadarDashboard must vendor this tag's CI build of madar-web.

## v0.23.0 (2026-12-11) — chrono and chrono-tz are gone; utoipa 6

**What changes:** the types, not the results. chrono and chrono-tz were marked unmaintained
(RUSTSEC-2026-0543/0555/0559); the owner chose `time` for instants and dates, and jiff's tz
database for zones (2026-12-11). Every rule gives the same answers: the day-bound, business-date,
wall-clock, week, shift, staff-pool and till vectors pass unchanged, and so do the wasm's 111.

- **Types.** An instant is `time::OffsetDateTime` (always UTC once read), a date `time::Date`,
  a wall time `time::Time`, a wall date-time `time::PrimitiveDateTime`; madar-time re-exports
  them (`madar_time::{OffsetDateTime, Date, Time, PrimitiveDateTime, Duration, Month, Weekday}`).
- **Zones.** `madar_time::Tz` replaces `chrono_tz::Tz`: a `Copy` handle over the tz database jiff
  ships (jiff-tzdb, tzdata 2026f), cut by madar-time's build script. The same 597 names parse,
  exactly and case-sensitively (`Factory` does not, as before). `MADAR_TZ_FILTER` replaces
  `CHRONO_TZ_TIMEZONE_FILTER` for the public wasm.
- **The wire, unchanged byte for byte.** `madar_time::wire` writes and reads instants, dates and
  times exactly as chrono 0.4.45 did (`rfc3339`, `rfc3339_z`, `rfc3339_opts`, `display_utc`,
  `rfc2822`, `strftime`, `parse_instant`, `parse_rfc3339`, `parse_date`, `parse_time`, …), and
  `madar_time::ser::{instant, at_offset, date, time, naive}` (and `_opt`) are the serde adapters
  every struct field uses. Pinned by `vectors/chrono_wire_vectors.json`, recorded from chrono
  itself. Two deliberate differences: a leap second is no time of day (`23:59:60` is refused as
  a time; as an instant it is still the next second, as chrono meant), and years stop at 9999.
- New: `madar_time::add_months` (chrono's `checked_add_months`), `to_rfc3339_in_opts`,
  `in_zone`, `local_datetime`.
- `madar_time::ext::{InstantExt, DateExt, TimeExt, NaiveExt}`: chrono's methods by their new
  names (`rfc3339()`, `rfc3339_z()`, `unix_millis()`, `utc_date()`, `ymd()`, `hms()`,
  `strftime()`, …), each the `wire` function. Never use the `time` types' own `Display`: it
  writes `9:07:55.0` where chrono wrote `09:07:55`.
- **utoipa 6** for the crates' optional OpenAPI schemas (madar-dawam, madar-inventory,
  madar-menu, madar-card). Instant fields declare `format: date-time` themselves.
- The wasm is smaller: `full` 1,380 → 751 KB, `public` 379 → 275 KB; the `.d.ts` files are
  unchanged.
- deny.toml ignores nothing.

## v0.22.0 (2026-12-09) — Who's serving can be named at the handover

**What changes:** nothing for existing callers; two additions. A branch may ask "Who's serving?"
when an order is handed over instead of at Charge (owner, 2026-12-09). The sale is taken with
nobody named; each handover (a counter sale's one, or each round of a dine-in bill) names who
served what it hands over, and the sale's credit is worked out again from every pick so far.

- `madar_money::serve::at_handover(basis, picks, allowed, charger)`: the sale's lines with every
  unit given a person. A line whose unit has no pick, or "who charged" (`Pick::Charger`), is the
  charger's; `Pick::Person` takes every unit of its handover; `Pick::Lines` (split by item) names
  units per line, and a line named with more units than it has is read as not named. Then
  `repair` with the charger as fallback (the charger is always allowed). `people`, `lead` and
  `shares` then work as for a split made at Charge.
- `BasisLine` (key, unit, quantity, value): a sale's "serve basis", stored with it. `Pick`,
  `PickLine`, `PickWire` (`{"charger": true}` | `{"person": id}` | `{"lines": [...]}`): the
  pick's wire form, read leniently (`Pick::read`).
- `madar_flow::flow::hand_over_event(&Folded)`: the last `hand_over` / `close_all` that applied,
  while the unit stands handed over. An undone hand over no longer credits anyone.

## v0.21.0 (2026-12-06) — An option can take an ingredient out

**What changes:** nothing for a view or a line without it. `madar_catalog::OptionView` and
`PricedOption` have a new optional field, `removes` (an `IngredientRef`): the ingredient
picking the option takes out of the drink ("Without cashews"). Absent, it is never serialized,
so every existing view, feed row and vector is byte-for-byte what it was, and old tills (whose
crate lacks the field) ignore it. A consumer that builds either struct field by field must name
it: the backend's loader (`orders::catalog_view`) does on its `feat/removes-option` branch; the
POS core builds `OptionView` with `..Default::default()`. Owner,
2026-12-05 (Sash Coffee): a per-option field, not a new group effect.

- `price_options`: copies the option's `removes` onto its `PricedOption`. The price is
  unchanged: a removing option is charged its price like any option (normally 0).
- `follow::families`: a removing option adds no family (it puts nothing in the cup).
- What it deducts is the consumers' rule, the same on both sides: the drink's OWN recipe lines
  of that ingredient, for the size ordered, are left out before any swap runs; an add-on's lines
  of it stay ("Extra Cashews" beside "Without cashews" still deducts its 2 g). The backend
  deducts by it (`orders::component_resolve`); the POS core's recipe preview shows it.
- `catalog_vectors.json`: four cases generated by the backend (a free "No vanilla", a priced
  "No espresso"; beside a milk swap, an extra shot and a coffee swap), merged into the shipped
  file. The seven legacy-only cases and their inputs are left as shipped.

## v0.20.2 (2026-12-05) — A stock count above a negative book is not flagged

**What changes:** a result. `madar_inventory::count::is_variance_flagged` now reads a book
below 0 as a book of 0: it flags only a count below 0. Before, a negative book kept the
two-sided percentage rule, so an item sold before any stock was entered (book −1) and then
counted at 70 was flagged and needed a reason. Owner, 2026-12-05: that is a surplus like any
first count. A positive book is unchanged (a shortage at the threshold, a surplus at double).

- `count.rs`: `b ≤ 0` flags iff `c < 0`.
- `count_vectors.json`: the four negative-book cases restated, the owner's case (−1 → 70) and
  the same at threshold 0 added.

## v0.20.1 (2026-12-04) — The order flow's action is `FlowAction` in the browser bundle

**What changes:** nothing on the wire, and no caller changes: the enum is `FlowAction` in
Rust with `madar_flow::flow::Action` (and `madar_flow::Action`) kept as an alias. v0.20.0's `full` bundle declared
two TypeScript types named `Action` (the order flow's and the stock transfer's), so its
`.d.ts` did not typecheck and no bundle was published for that tag. The order flow's is now
declared as `FlowAction`. Consumers pin v0.20.1.

## v0.20.0 (2026-12-04) — Five features: serve split, menu order, pagination, order flow, combined categories

One tag for five features built side by side. Each section below says what changes for each
side; nothing changes for a caller that does not adopt them. New crates: `madar-paging`,
`madar-flow` (both consumers add a line for the ones they use, on this tag).

### Who's serving, split across items

**What changes:** nothing for a sale that is not split. `madar_till::report::Sale` has a new
field (`shares`), so a consumer that builds a `Sale` field by field must name it: both
consumers do, on their `feat/serve-split` branches. Owner, 2026-12-04: a sale with several
items can be credited to several people, by item and by unit.

- `madar_money::serve` (new): the rule both sides run.
  - `people`: a line's value (what it adds to the subtotal) goes to its people by their units,
    exactly; a person's value is the sum over the lines.
  - `shares`: the subtotal, discount, tax, service charge, delivery fee and total are each given
    out over the people by their value (`alloc::split`, people in ascending id order: the
    remainder rule), so every figure adds up to the order's, to the piastre. When no line is
    worth anything the units are the weights.
  - `tip_prefill`, `tips_add_up`: the tip by the same weights; amounts a till states stand when
    they name only people of the split and add up to the tip.
  - `lead`, `by_size`: the person with the largest share (value, then units, then lowest id),
    which `orders.sold_by` holds for a split sale; the people largest first (a receipt's order).
  - `check` (the till's: every unit has a person) and `repair` (the server's: keep what is
    valid, give the rest to the order-level person, never refuse).
  - `refunded`: the money refunded so far over the people by their share of the total.
  - `vectors/serve_vectors.json` (hand-computed): 12 cases, 9 repairs, 6 refunds.
- `madar_till::report`: `Sale.shares` (`SaleShare { person, total, tip }`). `by_person` credits a
  split sale to each of its people by their own part of its tenders and tip, and counts it once
  for each of them: the lines still add up to `total_payments` and `total_tips`, the order
  counts may add up to more than the till's sales. A sale without shares folds as before.
  `till_report_vectors.json` gains the scenario `a_sale_split_across_the_people_who_served_it`
  (generated by MadarRust, as the others).

### The menu's items: by category, then A to Z

**What changes:** nothing until a caller adopts it; every existing function returns what it
did and every existing vector is unchanged. Owner, 2026-12-04: every screen that lists the
menu shows it by category first, then alphabetically inside each category.

- `madar_catalog::order` (new): the items' rule, next to the categories' rule.
  - An item is ordered by the place of its category (the category rule: `display_order`,
    the name the reader sees by code point, `id`), then its own name as the reader sees it
    (resolved for their locale), by code point, then its `id`.
  - An item whose category holds no place — it has none, its category is not among the
    reader's categories (deleted), or is switched off (`is_active: false`) — comes after
    every item that has one; those are ordered among themselves by name, then `id`.
  - `ItemKey`, `cmp_item`, `Places`, `ItemRow` and `sort_items` for a reader that holds localized
    views (the POS core); `Item` and `item_order(items, categories, locale)` for one that
    holds the API's rows (the server, the browser).
- `order::Category.is_active` (new, optional; missing or `null` is on). `category_order`
  does not read it. **A caller that builds `order::Category` field by field adds it**
  (MadarRust's public menu does).
- madar-web `public` and `full`: `item_order(items, categories, locale)`, and the
  `OrderItem` type; `OrderCategory` gains `is_active?`.
- `vectors/menu_order_vectors.json`: a new `items` list, 22 hand-computed cases.

### One pagination rule for both dashboards

**What changes:** nothing for the backend or the POS; neither reads it. A new crate,
`madar-paging`, holds how a paged list pages (owner, 2026-12-04), for the web dashboard
(through `madar-web`'s `full` package) and the Flutter dashboard (through its bridge):

- rows per page are 10, 25, 50, 100 or 200, default 25; a size that is not one of the five is
  the default (`normalize_size`);
- pages are 1-based; an empty list is one empty page; a page out of range is clamped
  (`page_count`, `clamp_page`);
- changing the size keeps the first visible row on screen (`page_after_resize`);
- the numbered window with gaps for a page, a page count and the cells available (`window`):
  never fewer than 5 cells, and a gap always stands for two pages or more;
- the pager as one answer (`view`): the range label's numbers, the two arrows, the window; an
  empty list is 0–0 of 0; a list with no total pages by what is known (the pages so far, the
  next when more rows exist) and has no "of";
- "go to page" (`go_to`): a whole number is clamped into range (0 is page 1, past the end is
  the last page), anything else is rejected; ASCII, Arabic-Indic and Eastern Arabic-Indic
  digits read;
- an export of `LARGE_EXPORT_ROWS` (5,000) rows or more is large (`is_large_export`): the
  dashboards confirm before starting it and never refuse.

`madar-web` `full` exports `paging_sizes`, `paging_default_size`, `paging_normalize_size`,
`paging_resize`, `paging_go_to`, `paging_view`, `large_export_rows`, `is_large_export`; `public`
exports none of them. `vectors/paging_vectors.json` is hand-computed.

### The order flow

**What changes:** nothing until a consumer calls it. New crate **madar-flow**: every paid
order is tracked until the customer has it (paid, preparing, ready, handed over; owner,
2026-12-04).

- `flow`: the steps, the events (`ready`, `unready`, `hand_over`, `close_all`, `reopen`,
  `till_close`, `cancel`) and `fold`, which gives a unit's state from EVERY event it has in
  the order they happened, whatever order they arrived in. `tap` (one tap hands over, ready
  or not), `may_reopen` (undo for half an hour).
- `map`: a kitchen ticket's `ready` / `firing` as `ready` / `unready`; an online order's own
  steps read in the flow's words (`out_for_delivery` reads as ready, "on the way").
- `late`: the branch's threshold (default 10 minutes, 1 to 240); strictly over it is late.
- `speed`: the speed report (handed-over units timed start to hand over; late; closed at till
  close and still open counted apart; cancelled left out) by branch, hour, person and kind.
- `ids`: a unit's id and the receipt's tracking token, both derived from the till's own key.
- Vectors: `madar-flow/vectors/{flow,online,late,speed}_vectors.json`, hand-computed.
- **madar-sync**: wire type `order_flow` (a state type, never required) and replay op
  `order_flow_event`; `vectors/replay_current.json` gains its envelope.
- **madar-web** (`full`): `flow_fold`, `flow_tap`, `flow_may_reopen`, `flow_from_online`,
  `flow_late_after_minutes`, `flow_late_bounds`, `flow_waited_ms`, `flow_is_late`,
  `flow_speed_report`, `flow_track_path`. `public` is unchanged.

### Combined categories, the POS's selling shortcut

**What changes:** nothing until a caller reads it. `madar_catalog::combined` (new): the rules of
combined categories, one extra entry of the till's category row that opens the items of several
categories (owner, 2026-12-04: "Drinks" for Hot coffee, Iced coffee and Tea). POS only: the
customer pages never read one, and `madar-web`'s `public` package exports none of it.

- `listed` / `for_branch`: which ones a branch lists and is offered: the organisation's, minus
  the ones hidden at that branch, plus the branch's own.
- `cmp`: their order: the organisation's before a branch's own, then `display_order`, then the
  name the reader sees by code point, then `id` (the category rule with the scope first).
- `sections` / `shown`: what one contains: its member categories in the manager's order, each
  under a heading (the category's name) with its items in the order the reader's menu lists
  them; a member that is deleted, switched off, unknown or has nothing to sell drops out; one
  with nothing left is not shown.
- `picture`: the manager's catalogue pick, else the kind its own name matches, else the first
  shown member category that has a picture, else none.
- `row`: the till's category row: combined first, then every real category.
- `madar-web` (`full` only): `combined_listed`, `combined_shown`, `category_row`.
- Pinned by the hand-computed `vectors/combined_category_vectors.json` (10 listing cases, 17
  layout cases, 4 row cases), run natively and through the wasm.

The items inside a member category keep the order of the list the caller passes: the menu has
no item order rule yet. When one lands in `order`, callers pass their items sorted by it.

## v0.19.3 (2026-12-04) — A sold dose says its standard

**What changes:** nothing until a caller writes a dose's name with it. `dose::written`: the
words after a dose option's name, "9.5 g (standard 7.0 g)" or "7.0 g (standard)", in English
or Arabic, so the amount is not read as something added on top (owner, 2026-12-04).

## v0.19.2 (2026-12-04) — A sale already made keeps its dose

**What changes:** nothing unless a caller sets `Selection.as_dialled`. Owner, 2026-12-04: when
a ceiling changes while orders are queued offline, they must go through, and be flagged when
reconciling.

- `Selection.as_dialled` (new, absent from JSON when false): the line was already made (an
  offline sale replayed). `dose::apply`, and so `price_options` / `price_line`, keep the
  dose it dialled even outside today's range (0 to `dose::MOST_TICKS`). A line rung now is
  held to the rule as before.
- `dose::outside` (new): the doses a selection dialled that the rule would not sell as
  dialled, with what it asked and what is allowed, for the owner's review.

## v0.19.0 (2026-12-04) — A size's own dose ceiling

**What changes:** nothing until a size is given a ceiling. `madar_catalog::dose`: a size of a
drink may carry its own `max` (`SizeAmount.max`), where it is less than the group's (owner,
2026-12-04: one drink, a single dials up to 15 g and a double up to 30). `amount` and
`default_for` hold the dose to it; `max_for` and `clamp_for` are what a dial asks. A size can
only narrow the group's range: a ceiling above the group's `max` is the group's.

- `SizeAmount.max` is optional and absent from JSON when unset: every stored view and every
  existing vector reads as before.
- `vectors/dose_vectors.json`: nine new cases.

## v0.18.0 (2026-12-03) — A counted surplus is not flagged

**What changes:** a result. `madar_inventory::count::is_variance_flagged` no longer flags a
counted row that is ABOVE a positive book quantity, unless it is at least double the book
(owner, 2026-12-03: a surplus is not a loss and should ask for no reason; double the book
is a unit or typing mistake). Stock counted where the book is 0 (a first count) is a
surplus too and is no longer flagged. Shortages and a negative book are as before.

- Server (finalize and the variance report), the web dashboard (wasm) and the Flutter
  dashboard (bridge) all read this one function; each changes when it adopts the tag.
- `vectors/count_vectors.json`: five existing surplus cases flip to `false`; eight new cases
  pin the double-the-book edge, both thresholds 0 and 100, and a negative book.

## v0.17.0 (2026-12-03) — A menu category's picture

**What changes:** nothing on a till or the server until they adopt the new module. Every
existing function returns what it did; every existing vector is unchanged.

- `madar-catalog::category_image` (new): which picture a menu category gets, in one copy.
  - **The catalogue** (`KINDS`, `CATALOG_VERSION` = 1): 59 kinds of category a café, a bakery
    or a casual restaurant in Egypt has (`coffee`, `hot_drinks`, `juices`, `desserts`,
    `sandwiches`, `shisha`, …). Each has a stable key, an English and an Arabic name, its
    match terms, and one picture.
  - **The art** (`art/category/<key>.svg`, `art(key)`, `art_fingerprint(key)`): original line
    drawings in one frame (a 48 grid, one 2.5 stroke, the ink `#101820` and a 14% wash of
    it), 32 KB in all, read in at compile time. A consumer draws the bytes of the tag it
    pins: the backend serves them, the till paints them offline. `art/category/README.md`
    has the set's rules and how to add a kind.
  - **The match** (`match_names`, `match_category`): a category's names (English, Arabic, the
    base name) read against the terms as whole words, after one folding: case, punctuation,
    English plurals, Latin accents, the Arabic alef/hamza forms, taa marbuta, alef maqsura,
    tatweel, diacritics, the article `ال`, Arabic-Indic digits. A term has a rank (a named
    dish, a way of serving, an ingredient or occasion, a generic word) and the one that tells
    the most decides. A name that lists two kinds (`Coffee & Tea`, `قهوة وشاي`) is ambiguous
    and answers nothing; a generic word (`Hot`, `Drinks`) answers only when the rest of the
    name is understood. When the names do not settle it, the items' names may, with at least
    two votes and three fifths of all the category's items.
  - **The order** (`resolve`): the shop's catalogue pick, its own upload, the match, the first
    item (by base name, then id) that has a picture, nothing. `Source` and `MatchedBy` are
    the wire names (`override_catalog`, `override_upload`, `matched`, `item`, `none`; `name`,
    `items`).
  - Pinned by the hand-written `category_image_vectors.json`
    (`madar_catalog::vectors::CATEGORY_IMAGE`; `category_image::vectors` holds its shape and
    the three runners): 230 name cases in both languages (positive, negative, ambiguous), 15
    contents cases, 14 resolution cases.
  - Not exported from `madar-web`: no browser resolves a category's picture, and the art is
    not linked into the wasm.

## v0.16.0 — The award window, tap to identify, and the dose (2026-12-02)

**What changes:** nothing on a till or the server until they adopt the new functions. Every
existing function returns what it did. One capability is new (`loyalty.tap.manage`, owner and
manager), so `ceiling_roles` in `plan_vectors.json` counts one more grant for those two roles;
every other vector is unchanged.

- `madar-plan`: `Topic::Loyalty` (wire name `loyalty`: `loyalty.tapped`, `loyalty.tap_resolved`)
  and `realtime_topics_with(plan, addons, role, taps)`. With `taps` off it is `realtime_topics`.
  With it on, a role that rings sales in an organisation that has loyalty (plan or add-on) also
  hears `loyalty`. This is the one stream a Free shop holds: Free with the Rewards add-on and
  taps on gets `loyalty` alone. `realtime_topics` itself never returns the topic. Pinned by
  `tap_topics` in `plan_vectors.json`.
- `madar-loyalty::tap` (new): `admit(now, last, pending_at_stand)` → sent, waiting, cooldown or
  busy; `is_waiting`, `expires_at`; `TAP_PENDING_SECONDS` (90), `TAP_COOLDOWN_SECONDS` (30),
  `TAP_MAX_PENDING_PER_STAND` (5), `TAP_LOG_DAYS` (30). Pinned by `loyalty_tap_vectors.json`
  (`madar_loyalty::vectors::TAP`).
- `madar-catalog::dose` (new): an option sold in an amount the teller dials (a coffee dose in
  grams). `GroupView` gains an optional `amount` (`AmountView`: `min`, `max`, `step`, `unit`,
  `default`, `by_size`), never serialized when absent, so every existing view and vector is
  byte-for-byte unchanged. `apply(item, selection)` settles each dose before `price_line`: a line
  that says nothing is made at the size's amount, a dialled amount is held to the range and
  snaps down to the step, and zero is an answer (the option is left out). `clamp`,
  `default_for`, `amount`, `option_of`, `doses`, `doubles_up`. Amounts are integers in TICKS
  (`amount × 10^decimals`, `decimals` 0 or 1), so a dose to a tenth (17.5 g) stays exact:
  `to_ticks`, `from_ticks`, `format`, `scale`, `charge`. `price_options` settles doses itself
  and prices a dose as ONE line (`quantity` 1, `unit_price` the whole dose's charge, the new
  `PricedOption.dose`), so nothing multiplies money by grams. Pinned by `dose_vectors.json`
  (`madar_catalog::vectors::DOSE`). Not exported from `madar-web`: no browser prices a dose.
- `madar-authz`: capability `loyalty.tap.manage` (id 158, owner and manager, behind the `loyalty`
  feature). Ids 200-255 are full; 158-199 were never issued and new capabilities continue there.

- `madar-loyalty::award` (new): when a sale's points may still be added, in one copy.
  `window_check(order_created_at, requested_at, now)` is the server's rule for a press of "add
  points" (not more than `FUTURE_SKEW_MINUTES` ahead of the clock, not before the sale, not more
  than `AWARD_WINDOW_HOURS` after it; `WindowRefusal::code` is the server's 409 code), and
  `window_open(order_created_at, now)` is whether the till still offers the button. Times are
  epoch milliseconds. Pinned by `loyalty_award_vectors.json` (`madar_loyalty::vectors::AWARD`).
  The backend (`loyalty::award::window_check`) and the POS core (`loyalty::award_window_open`)
  each kept their own copy of the hours and the comparison.

## v0.15.0 — One zone rule (2026-10-30)

**What changes:** nothing on a till or the server until they adopt the new functions. Every
existing function returns what it did; every vector is unchanged.

- `madar-time` gains the zone helpers both sides used to copy:
  - `DEFAULT_ZONE` / `DEFAULT_ZONE_NAME` (Africa/Cairo, the column default);
  - `parse_zone` (an IANA name only, never an offset);
  - `zone_or_default` → `Zone { tz, fell_back }`;
  - `today_in`, `offset_seconds`, `format_offset`, `to_rfc3339_in` (an instant at the zone's
    offset AT that instant), `minutes_of_day` (and `LocalParts::minutes_of_day`), `wall_clock`
    (`YYYY-MM-DD`, `HH:MM:SS`), `last_instant_of_day`;
  - `wall_instant(tz, wall, Repeated::{Earliest, Later})`, the general form of
    `local_instant`, plus `try_wall_instant`.
- `madar_time::testing`: `wall` / `wall_rfc3339` build a fixture instant from the wall clock at
  the zone's real offset, and `SEASONS` is a summer and a winter day. A test that wrote
  `+03:00` broke when Cairo went back to +02 on 2026-10-29.
- `madar-dawam::shift::wall_instant` is now `madar_time::try_wall_instant` with
  `Repeated::Later`: the same instants, one copy.
- `madar-web`: zone parsing goes through `parse_zone`; the browser packages export nothing new.

## v0.14.0 — The Z report by person (2026-10-30)

**What changes:** nothing on a till or the server until a sale carries a picked person. A till
where nobody was picked at checkout folds to exactly the figures it did before
(`by_person` is empty, and the server omits it).

- `madar-till::report`: `Sale` gains `sold_by` (who was picked as serving at checkout,
  `orders.sold_by`) and `teller` (who was signed in, `orders.teller_id`). `Figures` gains
  `by_person: Vec<PersonLine>`: the till's SOLD sales (not voided, not refunded) by the picked
  person, else whoever was signed in, each with its order count, tenders (the payment
  summary's figure) and tips, largest first. The lines add up to `total_payments` and
  `total_tips`; the drawer is shared and is not split. Empty unless some sale on the till has a
  `sold_by`. `report::by_person` is the same function on its own.
- The vector check reads `sold_by` / `teller_id` from the order rows and treats a missing
  `by_person` as empty (the server omits it then).
- Vectors (regenerated by MadarRust): every `order` row carries `sold_by` / `sold_by_name`
  (null where nobody was picked), and `till_report_vectors.json` gains
  `picked_people_by_person` — two picked people, an unpicked sale, a voided and a refunded
  picked sale — whose `expected` has `by_person`.

## v0.13.0 — The birthday gift's line rule (2026-10-24)

**What changes:** nothing on a till or the server until they adopt the new functions. Every
existing function and vector case is unchanged; the browser packages export nothing new.

- `madar-loyalty::gift` (new): `plan_gift(lines, programme, chosen, rewarded)`, which line of a
  sale may take the birthday gift: one unit, no balance; the line must exist, have a menu item
  and a unit, and not be a staff drink, a combo line or a line a points reward covers
  (`LOYALTY_GIFT_LINE`); the item must be a reward or "any item" on
  (`LOYALTY_GIFT_NOT_A_REWARD`); the member must hold an open gift (`LOYALTY_GIFT_NONE`),
  checked in that order. `gift_eligible` is the same line and item rule without the gift (the
  till's board, the lookup's list). `GiftRefusal::code` is the server's code. Moved from
  MadarRust `loyalty::gifts` and madar-core's `gift_eligible`. Pinned by the hand-written
  `loyalty_gift_vectors.json`.
- Like v0.7.x, the tag does not bump the workspace `version` (the crates' path dependencies
  name `0.6.0`).

## v0.12.0 — Rewards dashboard: the card as data, stamp tracks (2026-10-23)

**What changes:** nothing on a till or the server until they adopt the new functions. Every
existing function and vector case is unchanged; the `public` and `full` browser packages are
byte-identical in behaviour (no export added or removed).

- `madar-card` (new): the Rewards card as data (REWARDS_DASHBOARD_DESIGN.md). `tracks` — a card
  holds 1–4 stamp tracks; track 1 is the programme's own card; tracks 2–4 have a size, a name,
  a stamp, a colour and a list of menu items (a POS sale earns on them with the one "Add points"
  press, a stamp per unit or per sale; completing the track covers one unit of any of them), or
  no items (a counter-only track); `validate_tracks`, `track_card`, `can_complete`,
  `stamps_within_cap`. `design` + `grid` + `templates` + `validate` — the card-design schema
  (v1) on a 12×6 grid, the ready-made templates (the default is today's look) and the checks
  that keep a design renderable. `render` — where elements land on Apple's strip and Google's
  hero and the strip as SVG (the server rasterises it; the dashboard shows it). `text` — the
  passes' stepper and `stamp_unit` (points | order | item | stamp, the unit every card prints). `audience` — who a dashboard message goes to. `message` — what it may say
  and the send limits. Pinned by `card_design_vectors.json` and `card_rules_vectors.json`.
- `madar-loyalty::tracks` (new): `plan_tracks`, the redemption planner across a card's tracks
  (one reward per line, each track its own balance, one shared per-order cap; strict on the
  server, trimming on the till), `tracks_for_line` (the till's chooser), `track_programme`.
  A sale on track 1 alone is `plan` itself: every `loyalty_plan_vectors.json` case answers the
  same through it. Pinned by `loyalty_tracks_vectors.json` (hand-written).
- Capabilities `loyalty.card.design` (254) and `loyalty.broadcast` (255), owner and manager by
  default, behind the `loyalty` feature; no legacy cell.
- `madar-web`: a fourth, lazily loaded package `card` (`madar_card.js`): `card_rules`,
  `card_templates`, `card_default`, `card_validate`, `card_first_free`, `card_layout`,
  `card_svg`, `tracks_validate`, `track_card`, `card_stepper`, `card_stamp_unit`, `audience_validate`,
  `message_validate`, `message_line_for`. CI attaches `madar-web-card.tar.gz`.
- Like v0.7.x, the tag does not bump the workspace `version`. v0.11.1 (`send_cart_to_kitchen`,
  branch `feat/kitchen-cart-send`) is NOT in this tag: it was never merged to main.

## v0.11.0 — Wafa: the scan rule and plan add-ons (2026-10-19)

**What changes:** nothing on a till or the server until they adopt the new functions. Every
existing function and vector case is unchanged; two vector files gain cases.

- `madar-ids::scan::classify`: what a scanned or typed string is (a whole member card, a phone in
  its canonical form, or still partial). The POS core's `classify_scan_input` becomes a wrapper
  over it; `vectors/scan_vectors.json` pins it. `madar-web` (`public`) exports `scan_classify` for
  the Wafa teller page.
- `madar-plan` add-ons: `FeatureSet::union`, `entitlements_with`, `ceiling_with`, `apply_with`
  take the organisation's add-on features beside the plan (loyalty sold alone on Free). Add-ons
  add features only, never limits. The plan-only functions are the empty-add-on case.
  `plan_vectors.json` gains `addons`. No new `Feature` variant, so old `FeatureSet` decoders are
  unaffected.
- Like v0.7.x, the tag does not bump the workspace `version`.

## v0.10.0 — madar-menu: the self-serve menu import (2026-10-18)

**What changes:** nothing on a till or the server yet. A new crate; every existing function and
vector file is byte-identical, and the `public` browser package is byte-identical too.

- `madar-menu`: `BulkMenu` (the JSON a dashboard sends to `POST /menu/bulk`) and `validate`, the
  server's checks before it writes one; `foodics::parse` (feature `foodics`, the `csv` crate) reads
  a Foodics console export into a `BulkMenu` plus row warnings. Sizes come from a group with
  reference `size`, or from a group named like sizes that is pick-exactly-one with size-like
  options; one that fails the test stays a group with a `looks_like_sizes` warning.
  A milk/beans (swap) group is one pick at most (the dashboard's rule): `validate` refuses
  otherwise (`swap_not_single`), the reader reads a pick-many one as extras (`not_a_swap`). An
  item with sizes needs one on sale (`no_active_size`).
- `utoipa` feature (off by default): `ToSchema` on the bulk types, for the backend's OpenAPI.
- `confirm`: `replace_sentence` (EN/AR, shown by the dashboards) and `confirms_replace` (the
  server's check of the typed sentence, either language, compared like names).
- `madar-web` `menu`: a third browser package (`madar_menu.js`, 58 KB brotli) with `foodics_parse`,
  `bulk_validate`, `replace_sentence`, `confirms_replace`, for the dashboard to load when its import
  dialog opens. `public` and `full` carry none of it (`full` stays the size it was).
- `vectors/menu_import_vectors.json`: reader, check and sentence cases, run natively and through the
  `menu` package.

## v0.9.0 — checked casts and #[must_use] (2026-10-16)

**What changes:** two results, both only at absurd inputs. A deal whose `qty`/`get_qty` exceeds
u32::MAX (or whose `buy + get` overflows) is now refused as an invalid rule instead of truncating
in the 32-bit browser build or panicking; waste `value_of` refuses a total of exactly 2^63 instead
of capping it at i64::MAX. Every vector file is byte-identical.

- `#[must_use]` on ~40 pure functions returning `Option`, the permission answers and the
  `Decision` / `StaffDrinkDecision` types: a minor release, since a consumer that ignores one of
  them now gets an `unused_must_use` warning.
- Remaining unchecked numeric casts became `try_from`; `[workspace.lints]` + `clippy.toml` keep
  the cast, unwrap and clone lints on; `deny.toml` + a CI `deny` job (the release waits on it).
- Like v0.7.x, the tag does not bump the workspace `version`.

## v0.8.1 — the floor is on Free (2026-10-14)

**What changes:** `plans.free.features = ["floor"]`. Free keeps tables, the floor plan and open tickets
on its one till. Waiter handhelds stay at zero on Free, so `may_activate(Free, Waiter, _)` now refuses as
`plan_device_limit` (no feature), not `plan_feature`/floor. `authz-gen` no longer ties `waiter_devices = 0`
to the floor feature. Vectors updated; consumers regenerate and bump the tag together.

## v0.8.0 — the Free plan, defined once (2026-10-13)

**What changes on a till or the server: nothing yet.** A new crate and a new spec file; every
existing function and vector file is byte-identical. Nobody has a plan until a consumer reads one
(every organisation is Paid), and `topics_for_role` still lives in madar-core until its swap.
Like v0.7.x, the tag does not bump the workspace `version`.

- **madar-plan** (new; FREEMIUM_SPEC_2026-10-11.md §3): `Plan { Free, Paid }` (serde `"free"` /
  `"paid"`; anything else, `null` included, reads as Paid, so an old server never locks a paying
  shop out); `entitlements(plan)` → `Entitlements { features, limits, realtime }`; `ceiling(plan)` and
  `apply(plan, EffectiveSet)` (intersection with the plan's capabilities; limits and "ask a manager"
  fall with their capability; core capabilities always survive); `may_add_branch(plan, live)`,
  `may_activate(plan, DeviceKind, DeviceCounts)`; `downgrade_keeps(tills, picks)` (the owner's pick
  per branch, else the most recently used till, a never-used one last, ties to the smaller device
  id); `realtime_topics(plan, role)` and `Topic`; `Refusal { code, feature }` with `en()`, `ar()` and
  `message(locale)`. Codes: `plan_feature`, `plan_branch_limit`, `plan_device_limit`,
  `plan_no_realtime`, `plan_till_inactive`. A kind of device limited to zero (kitchen screens,
  waiter devices) refuses as the feature it needs ("Kitchen screens are on the paid plan.").
- **`realtime_topics` is madar-core's `realtime::topics_for_role`, moved.** Paid answers exactly
  what it answered (`kitchen`: kitchen, sync; `waiter`: tickets, kitchen, floor, bookings, sync;
  every other role: delivery, kitchen, tickets, orders, floor, bookings, tills, sync), as `Topic`s
  instead of strings. Free answers nothing: its tills open no stream. `Topic` is the backend's
  `realtime::event::Topic`, with the same wire names.
- **`authz/spec/plans.toml`** (new): nine features (`inventory`, `loyalty`, `online`, `bookings`,
  `floor`, `kitchen`, `dawam`, `branding`, `basira`), each a set of capability groups and
  key patterns, and the plans: Free has no feature, one branch, one POS device per branch, no kitchen
  screens or waiter devices, no realtime; Paid has all of them, unlimited. `branding` and `basira`
  gate no capability (nothing in the registry names them); the apps and the server check the feature.
- **authz-gen** validates `plans.toml` against `capabilities.toml` (every group and capability
  exists; no core capability behind a feature; a capability behind at most one; every non-core
  capability behind a feature or listed free, so a new capability never silently joins Free; Free
  never looser than Paid) and writes `crates/madar-plan/src/generated.rs`,
  `<dashboard>/src/generated/plans.ts` (`--dashboard`) and
  `<pos>/packages/app_core/lib/src/generated/plans.dart` (`--pos`). `--check` covers the Rust file.
- **madar-web `public` and `full`**: `entitlements(plan)` (the plan as a string; unknown is Paid),
  run through the wasm against `plan_vectors.json`.
- **`plan_vectors.json`**: both plans' entitlements, spot checks of the ceiling, the ceiling over
  every template's role grants (restaurant and café, each role, both plans), every limit at and past
  its boundary (a downgraded organisation's two branches included), the downgrade's picks, topics per
  plan and role, and the refusals' exact wording in both languages.

## v0.7.2 — the menu's order, one rule for the till, the public menu and the store (2026-10-13)

**What changes on a till: nothing** (the POS core's category sort moves here; its order is the
same except that two categories with the same position and the same name now order by id instead
of by whatever order they arrived in). **On the server and the customer pages:** the public menu
followed none of it (MadarRust `load_public_menu` listed categories `ORDER BY name`), so a shop
that dragged Coffee above Breakfast on the dashboard saw that on the till and the reverse on its
QR menu and online store. They now run this rule.

- **madar-catalog `order`** (new): the POS's rule (madar-core `menu::categories`) — categories by
  `display_order` (missing or `null` is 0), then the name the reader sees, compared by Unicode
  code point (Rust `str` order: not a locale collation, and not JavaScript's UTF-16 order), then
  `id`. `cmp` / `sort` over keys a reader already resolved (the POS core's views),
  `category_order(&[Category], locale)` over the API's categories (the indices in order), and
  `resolve_name` — madar-core's `menu::resolve` moved here unchanged (the exact locale, its
  language, `en`, the base name; an empty or non-text translation is none). `Translations`, the
  API's `name_translations` without a JSON value (non-text entries dropped). Hand-computed
  `menu_order_vectors.json`: 8 resolve cases, 13 order cases (ties, missing and `null` positions,
  a negative one, the same categories read in English and in Arabic, an untranslated name among
  Arabic ones, code points vs a collation and vs UTF-16, equal names, names equal only in Arabic).
  Menu items have no order of their own (`menu_items.display_order` was dropped in 2026-06):
  every reader shows them as the server lists them.
- **madar-web `public` and `full`**: `category_order(categories, locale)` → the indices in order
  (`OrderCategory` in the `.d.ts`; other fields of the API's categories are ignored), run through
  the wasm against `menu_order_vectors.json`. Brotli, wasm + glue: `public` 76 → 82 KB, `full`
  165 → 171 KB.

## v0.7.1 — the storefront cart and the loyalty card in the browser (2026-10-10)

**What changes on a till or the server: nothing.** New functions, three new hand-computed vector
files and new exports; every earlier function and vector file is byte-identical. The customer
pages' last TypeScript copies of a rule can now call the Rust.

- **madar-money `line`**: `CartLineShape` (`{ item: LineShape }` or `{ combo: ComboShape }`),
  `PickShape` (a combo pick's `quantity`, `surcharge_unit`, `extras_unit`), `combo_extras`,
  `cart_line_unit`, `cart_line_total`, `cart_subtotal`: what the server charges at intake (MadarRust
  `delivery::snapshot::resolve_cart_as`: an item is `line_total`, a combo is quantity ×
  `ComboQuote::unit_total`, the subtotal before deals is `CartQuote::items_total`).
  `cart_vectors.json`; every `line_total_vectors.json` case through `cart_line_total`, and every
  quoted case of `combo_vectors.json` through `cart_line_unit`/`cart_line_total`, agree.
  `LineShape` and `Addon` derive `tsify` behind the off-by-default feature.
- **madar-catalog `combo::choice_extra`**: what one unit of a pick adds to a combo's price from the
  public menu's choice (`MenuChoice`: its surcharge plus its size's `extra`; no size is the included
  one, a size the menu does not list adds nothing). `combo_menu_vectors.json`.
- **madar-loyalty `card`** (new): the server's `loyalty::model::earned_and_progress` and
  `MemberRow::view` ported as they are — `card(balance, cost)` → `rewards_ready`,
  `progress_to_next`, `points_to_next_reward` (the full cost on an exact multiple), `can_redeem` —
  and the pass's stamp row (`stamps`: filled steps clamped to the row, none past `MAX_STEPS` = 12).
  `loyalty_card_vectors.json`. The join page's TypeScript counted what is left from the balance,
  not the progress (6 of 5: 0 to go; the server says 4), and let a negative balance through.
- **madar-web `public` and `full`**: `cart_line_unit`, `cart_line_total`, `cart_subtotal`,
  `combo_extras`, `combo_choice_extra`, `loyalty_card`, `loyalty_stamps`, run through the wasm
  against the three new files (and the quoted combos). `public` now builds madar-money's `tsify`
  types and depends on madar-loyalty. Brotli, wasm + glue: `public` 71 → 76 KB, `full` 161 → 165 KB.

## v0.7.0 — the rules in the browser (2026-10-10)

**Three more exports for the web dashboard (`full` only); nothing existing changes.** Every
earlier function and vector file is byte-identical.

- **madar-units** `scale_qty(qty, factor)`: the recipe editors' "copy a size's recipe × factor",
  `round3(qty × factor)` half away from zero. The dashboards' `scaleQty` round a negative half up
  (-0.0005 → 0) and Flutter's `floor(x + 0.5)` misrounds above 2^52 thousandths; otherwise they
  agree. New hand-computed `scale_vectors.json`.
- **madar-web `full`**: `scale_qty`, `quantity_milli` (`purchase::milli`) and `delivery_cost` (the
  receive dialog's pro-rata hint: numbers in, an unrounded number or `{ error: <the server's
  message> }` out), run through the wasm against `scale_vectors.json` and `purchase_vectors.json`.
- **madar-web time zones**: `full` now bundles every IANA zone (the backend accepts all of them; a
  branch outside the filter made every date export throw), so the Europe/London vector cases run
  through it too. `public` keeps `scripts/tz-filter.txt`. Brotli, wasm + glue: `full` 105 → 156 KB.
- **madar-web `public`** gains `business_date` (the manage-booking page), with madar-time, chrono
  and the filtered chrono-tz: 53 → 72 KB brotli.
- **madar-web `full`**, the wall clock and Dawam money: `local_parts`, `local_instant`, `rates`
  (`{ monthly | daily | hourly }` in), `first_pay`, `select_late_tier` (the rung's index),
  `late_deduction_piastres` and `absence_deduction_piastres`. Decimals the dashboard holds as numbers
  (working days, a rung's value) are read as the decimal they print as. Run through the wasm against
  `wallclock_vectors.json`, `salary_vectors.json` (not `prorated`: the web computes none) and
  `ladder_vectors.json`. `full` 156 → 161 KB brotli.

**Vectors only; no result changes.** Three new files pin rules the dashboard re-implements in
TypeScript, generated by the existing code; every earlier vector file is byte-identical.

- **madar-time** `week_vectors.json` (`week_start`: every weekday, month/year ends, leap days) and
  `business_date_vectors.json` (`business_date_of`: Cairo on both sides of local midnight in winter
  and summer and across both DST changes, plus Riyadh, London, New York and UTC).
- **madar-till** `reconcile_vectors.json`: the live close check (`plan_lines`, `replay = false`) —
  the lines it plans, or the refusal (`RECONCILIATION_AMOUNT_REQUIRED` before
  `RECONCILIATION_NOTE_REQUIRED`; a blank note is no note; the cash line is never refused).

**The rules in the browser (SHARED_RULES_PLAN.md Step 3); nothing existing changes.** A new crate,
**madar-web**, binds the crates to WebAssembly for the web dashboard (`full`) and the customer
pages (`public`); `scripts/build-wasm.sh` builds them, CI runs the vector files through the wasm
and attaches both packages to each tag's release. madar-catalog, madar-money and madar-inventory
gain an optional, off-by-default `tsify` feature that derives TypeScript declarations for the
types madar-web passes across; with it off (as every consumer builds them) not a byte of their
code changes. No default feature, result or vector file moves.

**New rules (SHARED_RULES_PLAN.md Step 2, items 1–3); nothing existing changes.** New modules and
four new hand-computed vector files; `waste::value_of`, `convert`, `convert_with_density`,
`transfer`, `replenish` and `crate::milli` are untouched. No consumer calls them yet.

- **madar-money `cost`**: `line_cost`, `recipe_cost` (exact decimal sum of the known lines, rounded
  once half away from zero; a cost of 0 is known, a missing one makes it incomplete), `margin`,
  `food_cost_band` (good < 30 %, fair ≤ 40 %, poor above). `cost_vectors.json`.
- **madar-units**: `recipe_base_qty` (the server's `normalize_recipe_unit`, float for float) and
  `usable_qty` (what was typed). `recipe_qty_vectors.json`.
- **madar-inventory `purchase`**: `line_costs` and `delivery_cost` as the server's, but quantities
  round half away from zero like the column (D7: 0.0625 is 0.063; the server rounded to 0.062),
  `estimate_line_total` (exact, rounded once: 1.5 g at 50 000/kg is 75), `unit_cost_from_total`,
  `quantity_dec`, `milli`. `purchase_vectors.json`. Now depends on rust_decimal and madar-units.
- **madar-inventory `count`**: `is_variance_flagged` in whole thousandths (D1: book 1 counted 0.9 at
  10 % flags). `count_vectors.json`.

## v0.6.0 — warehouses (unreleased; MadarRust + dashboard)

**What changes on a till or the server: nothing for existing results.** One new crate; every
earlier vector file is unchanged.

- **madar-inventory** (new): `transfer::step(status, action)` — the one lifecycle table
  (requested → draft → dispatched → received, cancelled), the side (source/destination) and the
  capability each action needs (moving nothing or answering a request: `inventory.transfers.create`;
  receiving: `.edit`; cancelling stock in transit: `.delete`); `transfer::check_receive_line`
  (short / exact / over; over needs a note; whole thousandths); `replenish::suggest` (need to reach
  `par_max` from at-or-under `par_min`, less in transit and open inbound, capped by what the
  warehouse has that no draft claims); `api` — `BranchKind` and the transfer/replenishment/
  differences bodies, OpenAPI schemas behind `utoipa`. Pinned by `inventory_vectors.json`.

## v0.5.3 — POS metrics vectors catch up with the feed (2026-10-07)

**What changes on a till or the server: nothing.** `pos_metrics_vectors.json` is regenerated from
MadarRust: since MadarRust v1.8.0 every sold line in the `order` projection carries
`combo_slot_name_translations` (the combo slot's Arabic name), and the committed rows predated it, so the
server's `pos_metrics_vectors` test failed. The expected figures are unchanged.

## v0.5.2 — an add-on line follows the drink's choice (2026-10-05)

**What changes on a till or the server: nothing the server computes.** A move: the "follow the drink's
choice" pass (MadarRust `orders/component_resolve.rs`) now lives here, and the server runs it from here
with identical results (its `catalog_pricing_tests` capture, incl. `latte_shot_follows_decaf`, is
unchanged). The POS core runs the same function for its recipe preview and recipe card, which had shown an
extra shot on a swapped coffee as the catalogue's bean.

- **madar-catalog `follow`** (new): `families(&PricedOptions)` — milk and coffee, then every swap choice
  made on the line — and `follow_the_drink(&mut [DrinkLine], &families)`: an additive line of a following
  family takes the drink's first non-additive line of that category (matched by ingredient id), its
  quantity converted with `madar_units::convert`; across unit families it is left and reported
  (`Followed::Unconvertible`). Pinned by `follow_vectors.json` (hand-computed; case 1 is the server's
  capture).
- madar-catalog now depends on madar-units (same tag).

## v0.5.1 — tellers record staff drinks by default (2026-09-26; MadarRust v1.6.1, POS 0.10.0)

**What changes on a till or the server:** a teller now holds `orders.staff_drink.record` (223) by default,
so the till offers the staff-drink action without a manager. Owners and managers had it already. Existing
orgs were granted it on prod the same night (teller system roles, `source = template`), so this tag only
changes what a NEW org is provisioned with and the role editor's hint.

- `authz/spec/capabilities.toml`: `orders.staff_drink.record` defaults `om` → `omt`; the EN/AR hint now
  reads "On for tellers by default… turn it off to have a manager approve each one."
- `SPEC_HASH` 6c952ec193f4d94b → 24c0f2b2c6520bbe. The backend, the POS (`capabilities.dart`) and the
  dashboard (`capabilities.ts`) regenerate from this spec in the same release.

## v0.5.0 — combos and deals (tagged 2026-09-25; MadarRust v1.6.0, POS 0.9.0)

The new combos module (`COMBOS_CONTRACT.md`, owner answers §11). It sits on
top of the removal above, so this tag carries both.

**What changes on a till or the server: nothing for existing sales.** Every
earlier vector file is unchanged except the removal's own edits (above) and
one case appended to `loyalty_plan_vectors.json`.

- **madar-money `alloc`** (new): `split(total, weights)` — cumulative
  pro-rata in i128, half away from zero, the shares summing to the total
  exactly (all-zero weights split equally; negatives count as 0) — and
  `round_half_away`. Pinned by `alloc_vectors.json` (hand-computed).
- **madar-catalog `combo`** (new): `ComboView`/`SlotView`/`ChoiceView`,
  `PickIn`; `validate`, `quote` (P split over the parts by the INCLUDED
  size's price × pick quantity; a part's line total = share + surcharge;
  add-ons extra at their normal prices; a pick with no size takes its
  included size; a bigger size costs the owner's surcharge, else the
  difference, floored at 0), `choice_for`, `is_fixed`, `included_size`;
  `available` (inactive → branch → channel → window → a required slot left
  empty); `Channel`, `Sell`, `SellOverride`, `resolve_sell` — the owner's
  org-wide channel switches with per-branch overrides (§11.1: no per-combo
  toggles), which gate deals too (§11.2). Pinned by `combo_vectors.json`.
- **madar-catalog `deal`** (new): `DealView` (decodes the `deal_rule` feed
  row), `best`, `suggest` (the till: best first, never applied),
  `price_application` (the till's apply and the server's check, re-chunking
  exactly the given units), `auto_apply` (QR/online checkout, §11.2),
  `eligible_now`; a chunk's discount is split over its units by price.
  Pinned by `deal_vectors.json`.
- **madar-catalog `sale_window`** (new): `Window` (weekday bits, a
  half-open time range that may cross midnight, optional `valid_from`/
  `valid_to` dates — §11.3), `LocalNow`, `matches`, `open`, `weekday_of`. The
  weekday and the dates are judged on the day a window STARTED. No clock, no
  chrono. Pinned by `sale_window_vectors.json`.
- **madar-loyalty**: `Line.in_combo` (serde default; left out of the JSON
  when false, so the vector bytes of every earlier case are unchanged), new
  `Refusal::InCombo` (server: `REWARD_IN_COMBO`), new `Trim::InCombo` (the
  till), and `replay_lines` drops a combo's line. Deviation from contract §4:
  it asked to rename `Refusal::Bundle` to `InCombo`, but the removal had
  already renamed `Bundle` to `NoMenuItem`, so `InCombo` is an addition.
  New vector case `a_combo_part`, appended.
- **madar-sync**: `"deal_rule"` appended to `ALL_TYPES` (not to
  `REQUIRED_TYPES`: an older server still completes a snapshot).
- **authz**: 4 capabilities — `menu.combos.edit` (250), `menu.deals.edit`
  (251), `orders.deals.apply` (252, selling, approval, POS), `reports.bundles`
  (253). Deviation from contract §2.1 (ids 260–263): an id must be below 256
  (the `[u64; 4]` CapSet; more is a format bump), so the band is 250–253.
  `generated.rs` regenerated; the dashboard's and the POS's generated files
  are regenerated by their builders with `authz-gen --dashboard/--pos`.
- **Vectors, additive:** the order and feed projections gained combo and deal
  fields (`line_kind`, `combo_*`, `deal_minor`, `deals`; feed `kind`, `meal`,
  `combo`), appended to `pos_metrics_vectors.json`, `catalog_vectors.json`,
  `till_edge_vectors.json` and `till_report_vectors.json`. No earlier case
  changes its result.

## v0.5.0 (also) — combos removed (branch `chore/remove-combos`, shipped in the v0.5.0 tag)

The owner removed the combos (bundles) module on 2026-09-25; a new one will
be designed from scratch. Both consumers drop their combo code with the tag
that carries this (MadarRust / madar branch `chore/remove-combos`).

- **madar-money `line`**: `LineShape` loses `is_bundle` and
  `bundle_components`; `BundleComponent` and `component_surcharge` are gone;
  `charged_subtotal(per_unit, quantity)` loses its surcharge argument. The
  bundle cases leave `line_total_vectors.json`; every other case is
  unchanged. `bill_vectors.json` is unchanged.
- **madar-loyalty**: `Refusal::Bundle` is `Refusal::NoMenuItem` (token
  `no_menu_item`): a line with no menu item is still never a reward. The
  vector case `a_bundle` is `a_line_with_no_menu_item`.
- **madar-catalog**: the four `component_*` cases leave
  `catalog_vectors.json` and `Expected::Component` goes; `price_options`
  stays (it is `price_line`'s own). The backend's
  `catalog_pricing_tests` drops the same cases when it bumps.
- **madar-sync**: `bundle` stays in `ALL_TYPES` (the server answers it,
  empty, for tills from before) and leaves `REQUIRED_TYPES`.

## v0.4.0 — every deferred item: the server calls the crates (2026-09-25)

New crate `madar-loyalty`; new pieces in `madar-money`, `madar-catalog`,
`madar-dawam`. The backend's pinned copies are gone: it calls the crates.

- **madar-money `bill`**: `price_bill_on` (the assembly over a subtotal a till
  STATED, the server's reading when it priced no reward or staff comp
  itself), `price_subtotal` (the discount and the engine over a subtotal
  already held), `rule_of` (a stored discount rule: a percentage is a
  fraction, fixed is minor units). `price_bill` and `price_open_bill` call the
  same steps; nothing they return changed.
- **madar-loyalty** (new): `plan(lines, programme, asks, mode)` — which of the
  asked rewards a sale takes. `Mode::Server` is the backend's `plan_strict`
  (the first refusal, in its order); `Mode::Till` is the till's reward board
  (trim, name the first trim). `replay_lines` is the backend's replay of a
  refused plan. Pinned by `loyalty_plan_vectors.json` (27 cases, each with
  the till's plan, the server's verdict and the replay's lines) and two
  invariants: a trimmed plan is one the server takes; a plan the server
  takes is not trimmed.
- **madar-catalog `staff`**: `comp_input(item, line)` — the staff comp's input
  (catalogue sizes for a sized line, with the branch's price; the attached
  required groups that are not swap groups, options by the allow-list) — the
  backend's SQL builder, moved. `ItemView.groups` (`GroupView`) carries the
  item's attached groups; skipped when empty, so every existing view
  serialises as before. Pinned by `staff_input_vectors.json` (75 staff lines,
  written by the backend from its SQL builder while both ran).
- **madar-dawam**: the offline stamp derives its OpenAPI schema behind the
  new `utoipa` feature (the backend's schema `OfflineStamp`, now with a
  description).
- **madar-dawam** (Dawam, DW1/DW3/DW6): `shift::instants` / `wall_instant` —
  a shift's wall-clock times placed as the server's roster SQL places them
  (`(date + time) AT TIME ZONE zone`: a time that happens twice is the later
  one, a time in the spring gap is read at the offset before the jump, the
  end on the next date when it does not come after the start), pinned by
  `shift_vectors.json` (104 shifts on Cairo, Beirut, Berlin, Riyadh and UTC
  DST days, each checked against Postgres); `pay::percent_of_salary` — the
  server's `salary × percent ÷ 100`, half away from zero, pinned by
  `percent_vectors.json` (108 cases, each checked against Postgres's
  `round(numeric)`); `presence::LOW_BATTERY` (15).
- **Docs**: madar-till's fold and carryover picker are what the backend runs.

**The backend (a move; its results did not change):** the order path's bill
(create order, the ticket settle, the table bill's preview, the delivery
intake) is `price_bill_on` / `price_subtotal` / `rule_of`, a line's extras
`line::extras_per_unit`; the till's drawer, Z report and close lines are
`madar_till::report` over the rows it loads, the carryover
`carryover::last_close_declared` over its two candidates; a sale's rewards are
`madar_loyalty::plan` (strict); a staff line's comp input is
`madar_catalog::staff::comp_input` over the order's loaded catalogue, whose
feed `pricing` now carries the item's groups; `OfflineStamp` is madar-dawam's.
The Dawam salary percentages (two Rust copies), the roster week and the
low-battery line are madar-dawam's / madar-time's; the SQL twins
(`dawam_advance_cap`, an adjustment's value, the roster's shift placement) are
pinned to the crate by `tests/dawam_shared_rules_tests.rs`.
Pinned by the till vectors (the SQL's own answers), the bill vectors rung
through `POST /orders`, new order-path tests (service charge, reward, staff
drink, discount, split tender and change), the staff input vectors (the SQL
builder's answers) and the backend's whole suite.

**What changes on the server (DW1, deliberate):** the roster suggester
placed its slots with chrono's `.earliest()` while the roster itself (SQL)
placed the same shift as Postgres does; it runs `shift::instants` now. On
Cairo's spring-forward day (2026-04-24) a shift starting 00:30 is now
suggested at 2026-04-23T22:30Z (it had no slot at all); on the fall-back
night (2026-10-29) a shift starting 23:30 sits at 21:30Z (was 20:30Z, an hour
early) — where the roster puts it.

**What changes on a till built against v0.4.0** (the server's inputs, where
the till read its mirror its own way; a tablet in the field keeps its old
reading until it updates):

- A staff drink's comp is judged on the choice groups the server ships in the
  item's `pricing` (from a v0.4.0 server): a required group's DEFAULT option
  sets the allowance on every menu (the till's legacy path took the cheapest,
  so a required group with A 5.00 default picked and B 3.00 comped 3.00 and
  charged 2.00; now 5.00 and 0.00, as the server books it); a non-swap group
  holding a swap option, and an item-private optional in a group, are judged
  as the server judges them; sizes carry the branch's price beside the
  catalogue's. From an older server the till reads its mirror as before.
- The reward board, the table bill's preview and the rest are the same
  rules run from one copy: no figure changes.

**What changes in the staff app's core built against v0.4.0 (DW3,
deliberate):** a percent-of-base bonus or deduction the server sent no amount
for is priced with `pay::percent_of_salary` (the POS staff screen's
`adjustment_view`, the last f64 copy): 33.3 % of a 1500 salary is 500 (was
499), a negative percentage 0. The Dawam app itself already showed the
server's `value_piastres` only. Its shift placement (`dawam.rs`) now calls
`shift::instants` (the same Postgres rule it had copied: no figure changes),
its low-battery line is `presence::low_battery`, and its manager tabs are
decided by `madar_authz::Cap` values (DW6), not strings.

## v0.3.0 — C, catalogue pricing (2026-09-24)

New crate `madar-catalog`: how a sale line is priced from the catalogue.

- The rule is the SERVER's, moved from MadarRust `orders/handlers.rs`
  (`catalog_unit_price`) and `orders/component_resolve.rs` (`swap_target`,
  `collapse_families`, `merge_sized_option_lines`, the pricing half of the
  resolver) with its two swap-family tests. The server's results did not
  change: every case of `catalog_vectors.json` (54 lines over 7 items and
  20 options) was checked against the order path's answers taken before the
  move, stock deductions included.
- `view`: `CatalogView` — an item (sizes with their branch prices, the
  branch's item price, the recipe's lines per size and its default size, the
  swap bases' candidates, the optional fields) and the options (price, type,
  group, effect, swap category, the ingredient it replaces, its lines per
  size). The backend builds it from SQL; `feed` rebuilds it from the
  `pricing` the backend now ships on every `/menu-items?full=true` row and
  every add-on row.
- `price`: `price_line`, `price_options` (a bundle component), `unit_price`,
  `option_charge` / `is_recipe_choice` (what a sheet shows and preselects),
  `swap_target`, `collapse_families`, `merge_sized_lines`.

**What changes on a till built against v0.3.0** (the server's answer, where
the till's own swap families and size rule disagreed; a tablet in the field
keeps its old pricing until it updates, and the server flags — never
refuses — a sale priced the old way):

- An explicit `swaps` group (a tea group over a black-tea recipe): green is
  charged the 400 difference, not 700; the recipe's black is free, not 300.
- An option sharing the recipe's ingredient with the default (a "barista
  whole" at 300 beside whole milk at 0) is the recipe's own choice: 0, not 300.
- A swap is charged over the recipe's option in the chosen option's own group
  first, the active ones before an inactive one (not over
  `default_milk_addon_id`).
- A swap group picked twice keeps the LAST pick once, where it was picked
  (a till sent vanilla ×2 + caramel as additive: 650; now caramel ×1: 50).
- A line with no size is the branch's item price, else the lowest active
  size (was the lowest size); an inactive size or a size only the branch
  prices takes the server's fallback.
- An optional field offered on another size only is skipped.
- The recipe preview swaps what the rule swaps.

## v0.2.0 — B2, the second extraction (2026-09-24)

New crates `madar-till`, `madar-units`, `madar-ids`, `madar-dawam`; new
modules in `madar-money`, `madar-sync`, `madar-authz`.

- **madar-money v2**
  - `line`: a line's total, the bundle component surcharge (per component
    unit, M3 — the server's rule).
  - `bill`: `net_line` (staff comp, then the reward), `price_bill`,
    `refusal`, `price_open_bill` (a table bill's preview), `change_due`,
    `negative_leg` / `legs_cover` / `recorded_tender`.
  - `discount`: `ask_from` / `percent_bps_of` (moved from the backend),
    `bps_of_rate`, `figures`, `request_for` — the server's rounding
    (Decimal round-half-even).
  - `waste`: `value_of`, and the server's input rules (above 0, at most
    1 000 000, nothing once converted, whole pcs for a menu item).
- **madar-till**: the drawer / Z report fold, the carryover picker,
  close reconciliation. `till_report_vectors.json` moved in byte-identical;
  `till_edge_vectors.json` and `carryover_vectors.json` are new.
- **madar-units**: units, families, conversion, the density bridge.
- **madar-ids**: the canonical phone (`phone_vectors.json` moved in
  byte-identical), order-ref formats, the member card token.
- **madar-sync v2**: the `/sync/replay` envelopes (`replay::ReplayOp`, 29
  ops, the permanent aliases) and `replay_current.json`, the current
  release's envelopes.
- **madar-dawam**: the geofence, the pay period, the offline stamp's type
  and the anchor's format.
- **madar-authz**: `acts::void_facts` / `VoidAsk`; `pin::verify_offline_pin`
  and `TEST_PHC`. The registry and authz-gen's outputs are unchanged.

**What changes on a till built against v0.2.0** (the server's behaviour was
taken in every case; a tablet in the field keeps its embedded copy until it
updates):

- A discount's basis points and a fixed preset's value round half-to-even,
  as the server judges them (0.00025 → 2 bps, not 3; a preset of 12.5 → 12),
  and a settle's legacy 0-100 percentage is read as the server reads it.
- A table bill whose subtotal went below zero previews at 0.
- The drawer's close lines: a payment method named with a tab is a method; a
  cash method with no creation time is picked last as the fallback name; the
  lines shown for a queued close are the server's planner's (trimmed notes, a
  named-but-unused method gets its line).
- A waste above 1 000 000, or one that converts to nothing in its
  ingredient's unit, is refused before it is queued.
- A void's age is whole minutes of the exact difference (it used whole
  seconds first).
- The geofence distance uses the server's `atan2` form (sub-millimetre).
- A malformed `X-Dawam-Time` anchor no longer yields a server time.

## v0.1.0 — B1, the first extraction (2026-09-23)

`madar-authz` (with its spec and authz-gen), `madar-money` v1 (tax engine and
channel rule, refund split, staff pool / comp rule, reward cover, metrics),
`madar-time`, `madar-sync` (type lists, ledger classification, R-checksum,
kitchen ids). A pure move: no result changed.
