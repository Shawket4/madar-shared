# Order flow: working design and handoff

**A working handoff document. Remove it before release.** Written 2026-12-04 on the Linux
box by the Claude session building the feature, so another session can continue.

## Next steps: where to resume

The feature moved to the MacBook on 2026-12-04 (owner's decision). Branch `feat/order-flow`
exists in all four repos, cut from `origin/main` (madar-shared `858e677`, MadarRust
`bc1886b`, madar `5e723ad2`, MadarDashboard `4db2e4e6`). **Only madar-shared has commits**;
the other three branches are untouched bases.

1. Read sections 1 and 2 (what is decided and built), then section 3 (the stage 2 plan).
2. **Resume at stage 2, step one: the MadarRust migration** (section 3.1), then
   `src/order_flow/` (3.2), then the tests (3.3). No MadarRust code exists yet.
3. Build consumers against this branch with `dev/link.sh on <consumer>` (madar-flow is a NEW
   crate, not in tag v0.19.3: add `madar-flow = { git = …, tag = "v0.19.3" }` to the
   consumer beside the other madar-shared lines; the link's `[patch]` supplies it locally).
   Link OFF before committing a consumer. The consumer commits will not build unlinked
   until the owner tags madar-shared and bumps the pins: that is expected, say so.
4. Then stages 3, 4, 5 (section 4). Stop at a stage boundary if short of road.
5. At the end: the brain notes (`Features/Order flow.md`, `Memory/madar-order-flow.md`, a
   line in `Memory/MEMORY.md`), none of which is written yet, and delete this file.
6. Release steps for the owner, in order: tag madar-shared; bump the tag in MadarRust and
   `madar/rust-core` (`cargo update`, Cargo.lock); vendor the RELEASE wasm in MadarDashboard
   (`npm run sync:rules`); deploy backend, then POS, then dashboards.

Hard limits that still apply: local commits only, no push / PR / tag / deploy / workflow
runs; never `cargo fmt` in MadarRust or `madar/rust-core`; never `dart fix` in madar;
generated files (openapi.json, orval client, madar-api, the Dart client, FRB bindings) in
their own commits; never commit a locally built wasm or a `dev/link.sh` link.

State when written: **stage 1 (madar-shared) is done and committed** on `feat/order-flow`
(`e6b69f2`, plus the commit that adds this file). **Stage 2 (MadarRust) is designed below but no code is written yet**; stages 3
to 5 are not started. Nothing is pushed, tagged or released.

The owner's decisions (do not reopen) and the brief are in the Madar brain:
`Memory/madar-order-flow.md` once written; until then, the brief is: paid → preparing →
ready → handed over; counter sales, dine-in rounds and online orders; one tap hands over
where no kitchen screen sets ready; a strip on the Sell screen plus Queue › Orders; dine-in
rounds flow independent of payment with a "close all" after charging; a tracking QR on the
receipt; a per-branch switch, off by default, with the receipt QR as its own switch under
it; late threshold (default 10 min, per branch); leftovers closed at the last till's close as
"closed at till close"; dashboards get a live view, steps on the order detail and a speed
report.

## 1. The one big decision: fulfilment is tracked SEPARATELY from `orders.status`

`orders.status` is never written by this feature. `preparing` and `ready` stay unused in the
`order_status` enum. Reasons:

- Every insert writes `completed`; `SOLD` (`status::text NOT IN ('voided','refunded')`) and
  `TENDERED` (`status::text <> 'voided'`) in `MadarRust/src/orders/mod.rs` are the revenue
  and drawer predicates. They would still pass for `preparing`/`ready`, but equality readers
  would not: anything that reads `status = 'completed'`, old tills' order lists, the partner
  API and analytics would see a sale change meaning.
- A dine-in ROUND and an online order before finalize have no `orders` row at all, so a
  status on `orders` cannot carry them.
- Offline taps must be order-independent (a fold over events); a single status column is
  "last write wins".

Files in MadarRust `src/` that read an order/row `status` (grep, 2026-12-04; **not each
reviewed line by line**, because nothing here writes the column, so none can change):
`analytics/{compile,schema,schema/loyalty,schema/service}.rs`, `bin/report_rollup_reconcile.rs`,
`customers/handlers.rs`, `delivery/staff.rs`, `insights/handlers.rs`,
`integrations/handlers.rs` (partner API), `inventory/handlers.rs`, `loyalty/{handlers,gifts,
broadcasts}.rs`, `orders/handlers.rs`, `refunds/handlers.rs`, `reports/{handlers,legal,peaks,
pos_metrics,sales}.rs`, `sync/pull/projection.rs`, `tills/{handlers,rows}.rs`, `rollups.rs`.
The stage 2 test "revenue and every existing report unchanged with the switch on" must pin
this: run the same sales with the switch off and on and compare report bodies byte for byte.

## 2. Stage 1, done: madar-shared (`crates/madar-flow`, new crate)

Instants are epoch milliseconds everywhere in the crate.

- `flow.rs`
  - `Step`: `preparing`, `ready`, `handed_over`, `closed_at_till_close`, `cancelled`
    (`is_open()` = preparing or ready).
  - `Kind`: `counter` (a counter sale), `round` (one fired dine-in round), `online`.
  - `Action`: `ready`, `unready`, `hand_over`, `close_all`, `reopen`, `till_close`, `cancel`.
    `is_a_tap()` = hand_over, close_all, reopen (the only ones a client may send).
  - `Source`: `till`, `kitchen`, `dashboard`, `system`.
  - `Event { id, action, at, by, source }`; `State { step, started_at, ready_at, done_at,
    done_by }`.
  - `apply(state, event) -> Option<State>` and `fold(started_at, events) -> Folded { state,
    history: [Entry { event, applied, step }] }`. The fold sorts by `(at, action rank, id)`
    (rank: cancel < ready < unready < hand_over = close_all < reopen < till_close), dedups
    by id, and applies in that order. Transitions:
    - `ready`: preparing → ready. `unready`: ready → preparing.
    - `hand_over` / `close_all`: preparing or ready → handed_over (`done_at`, `done_by`).
    - `reopen`: handed_over → ready if `ready_at` is set, else preparing.
    - `till_close`: preparing or ready → closed_at_till_close, only when `event.at >=
      started_at` (yesterday's close never closes today's order).
    - `cancel`: anything but cancelled → cancelled. Final: nothing applies after it.
    - Anything else does not apply: it stays in the log and changes nothing.
    - A recorded time is clamped to `>= started_at` (a till whose clock runs behind).
  - `tap(kind, step)`: `hand_over` for an open counter or round unit, ready or not; `None`
    for online (it has its own screen) and for finished units.
  - `may_reopen(kind, state, now)`: handed over within `REOPEN_WINDOW_MINUTES` (30). A SCREEN
    rule only; a late reopen that arrives by replay is still folded.
    `UNDO_TOAST_SECONDS` = 6.
  - `round_is_gone(live_lines)`: a round with no live bill line is cancelled.
- `map.rs`
  - `from_kitchen(status)`: `ready` → `Action::Ready`, `firing` → `Action::Unready`,
    `voided` → `None` (the bill decides cancellation, because in `kds` routing mode a kitchen
    ticket carries only the lines routed to a station).
  - `online_step(status)` / `from_online(&OnlineOrder) -> Option<OnlineView { state,
    on_the_way }>`: received → not in the flow; confirmed, preparing → preparing; ready →
    ready; out_for_delivery → ready with `on_the_way` (no exact flow step: the one state
    with no clean mapping); delivered → handed_over; cancelled → cancelled; rejected → not
    in the flow. The wait starts at `accepted_at`, else the oldest step time on the row,
    else `created_at`.
- `late.rs`: `DEFAULT_LATE_AFTER_MINUTES` 10, range 1..=240, `late_after_minutes(setting)`,
  `waited_ms`, `is_over`, `is_late(state, now, setting)` (strictly over the threshold;
  cancelled is never late).
- `speed.rs`: `report(rows, branches) -> Report { total, by_branch, by_hour, by_person,
  by_kind }` of `Figures { handed_over, avg_seconds, median_seconds, p90_seconds,
  avg_ready_seconds, late, closed_at_till_close, open }`. Timed = handed over; average
  rounded down; median and p90 nearest-rank; late = timed and over the branch threshold;
  closed at till close and open counted apart; cancelled left out; the hour is the
  branch's own clock at the start (`madar_time`), by person = `done_by`.
- `ids.rs`: `unit_id(key)` = UUIDv5(`UNIT_NS`, key), `track_token(key)` = UUIDv5(`TRACK_NS`,
  key), `track_path(token)` = `/track/o/<token>`, `track_url(origin, token)`.
  - counter unit: key = the sale's `idempotency_key` (the till's client order UUID), else
    the order's row id. Token: same key.
  - round unit: key = the round's `idempotency_key`, else `open_ticket_rounds.id`. Token:
    key = the TICKET's `idempotency_key`, else `open_tickets.id` (one receipt covers every
    round; the token also groups a bill's units for "close all").
- Vectors (hand-computed): `crates/madar-flow/vectors/{flow,online,late,speed}_vectors.json`,
  exposed as `madar_flow::vectors::{FLOW, ONLINE, LATE, SPEED}`.
- `madar-sync`: wire type `order_flow` appended to `ALL_TYPES` (state type, not in
  `REQUIRED_TYPES`, not a ledger type); replay op `order_flow_event` in `OPS` and
  `ReplayOp::OrderFlowEvent { teller_id, branch_id, request }`; its envelope was added to
  `vectors/replay_current.json` BY HAND. It must be regenerated from madar-core in stage 3
  (`MADAR_WRITE_REPLAY_FIXTURE=1`, test `lifecycle_tests::replay_fixture`) and compared.
- `madar-web` (`full` feature only; `public` unchanged): `flow_fold`, `flow_tap`,
  `flow_may_reopen`, `flow_from_online`, `flow_late_after_minutes`, `flow_late_bounds`,
  `flow_waited_ms`, `flow_is_late`, `flow_speed_report`, `flow_track_path`.
  `node/vectors.test.mjs` runs the four vector files through the wasm.

Verified: `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features -- -D
warnings` clean, `cargo test -p madar-flow -p madar-sync -p madar-web --all-features` (30 + 5
pass), `scripts/build-wasm.sh` then `node --test node/vectors.test.mjs` 96/96. Not run:
`cargo deny check`, the MSRV 1.88 build, the whole-workspace test.

## 3. Stage 2, planned: MadarRust

### 3.1 Schema (one migration, additive)

`branches` gains:
- `order_flow_enabled boolean NOT NULL DEFAULT false` (the switch),
- `order_flow_receipt_qr boolean NOT NULL DEFAULT false` (the QR's own switch; only read
  when the first is on),
- `order_flow_late_minutes integer NULL CHECK (BETWEEN 1 AND 240)` (NULL = default 10).

They ride the `branch_settings` feed row (add keys in `src/sync/pull/projection.rs`; the
existing `sync_emit_branches` trigger re-emits on change) and `PATCH /branches/{id}` (the
`pick_teller_at_checkout` pattern, migration `20261030090000_teller_pick.sql`,
`src/branches/handlers.rs`).

`delivery_orders` gains `accepted_at timestamptz NULL`: set once, the first time the order
leaves `received` (`src/delivery/staff.rs` `set_status` ~409 and `finalize` ~733, as
`COALESCE(accepted_at, now())`), backfilled from the oldest step time. Needed because
`set_status` NULLs every step timestamp except the landed one, so the accepted time is lost
once the order moves on.

`order_flow_units` (one row per counter or round unit; online orders have NO row, they are
read from `delivery_orders` through `madar_flow::map::from_online`):

| column | notes |
|---|---|
| `id uuid PK` | `madar_flow::ids::unit_id(key)`; never a default |
| `org_id`, `branch_id` | NOT NULL, FK |
| `kind text` | CHECK in (`counter`, `round`) |
| `order_id uuid NULL` | FK orders ON DELETE CASCADE; set for `counter` |
| `open_ticket_id uuid NULL`, `round_id uuid NULL` | set for `round` |
| `track_token uuid NOT NULL` | `ids::track_token(key)`; indexed; groups a bill's rounds |
| `step text` | CHECK in the five `Step` words; the FOLD's result, never written directly |
| `started_at`, `ready_at`, `done_at timestamptz`, `done_by uuid` | the fold's result |
| `label` columns for the strip, frozen at creation | `order_ref`, `order_number`, `customer_name`, `table_label`, `round_number` |
| `created_at`, `updated_at` | |

`order_flow_events` (the log; one row per event, idempotent on the client-minted id):

| column | notes |
|---|---|
| `id uuid PK` | the event id; `ON CONFLICT (id) DO NOTHING` |
| `org_id`, `branch_id` | NOT NULL |
| `unit_id uuid NULL` | NO foreign key: an event may arrive before its unit |
| `track_token uuid NULL` | set for `close_all` (bill scope) |
| `action text` | CHECK in the seven `Action` words |
| `at timestamptz` | when it happened (the till's clock, clamped to not after now) |
| `recorded_at timestamptz DEFAULT now()` | when it arrived |
| `by uuid NULL`, `source text`, `device_id uuid NULL` | who / where |

Scopes: `unit_id` set = that unit; `track_token` set and `action = 'close_all'` = every
round unit with that token; `action = 'till_close'` with neither = every unit of the branch
that started at or before it.

Both tables: RLS `tenant_isolation` exactly as `20261201100000_loyalty_taps.sql`, grants to
`madar_app`. `order_flow_units` is a sync source table for wire type `order_flow`:
`sync_emit` trigger, a `sync_live_order_flow(r)` rule (open, or finished within the last 12
hours so the Orders list can show and reopen recent ones; the sweeper emits the time-based
delete), and the three catalogue functions must be re-created with the new type added:
`sync_live_rows()`, `sync_source_tables()`, `sync_types()`, plus the
`sync_changes_type_check` CHECK (`20261016110000_tenant_keys_and_checks.sql` line ~100).
**Take the current bodies from a freshly migrated database with `pg_get_functiondef`, not
from an old migration file**, and see trap T1.

### 3.2 Module `src/order_flow/` (new)

- `mod.rs`: `refresh(conn, unit_id)` = load the unit's `started_at`, load its events (own +
  bill `close_all` by `track_token` + branch `till_close` with `at >= started_at`), call
  `madar_flow::flow::fold`, write `step/ready_at/done_at/done_by` when changed. Every writer
  goes through `record(conn, NewEvent)` = insert the event (`ON CONFLICT DO NOTHING`) then
  `refresh` each unit it covers. Convergence follows: state is always the fold of the stored
  events.
- `start_counter(tx, order)` called in `orders::handlers::create_order_once` just before
  `tx.commit()` (~3864), **live AND replay** (this is what makes an offline-rung order enter
  the flow; the kitchen ticket stays live-only as today), when the branch switch is on, the
  order is NOT a ticket settle (`ticket.is_none()`) and not a delivery finalize. Unit id
  from `body.idempotency_key` else `order.id`; `started_at` = the order's `created_at` (the
  till's time on replay). `ON CONFLICT (id) DO NOTHING`, then `refresh` (events may already
  be waiting).
- `start_round(tx, …)` called in `tickets::fire_round` (`src/tickets/mod.rs` ~755; runs for
  every create and round, live or replayed), when the switch is on. Unit id from
  `round_idem` else `round_id`; token from the ticket's `idempotency_key` else its id.
- Kitchen: in `kitchen::kds::set_bump_inner` (`src/kitchen/kds.rs` ~81), inside its
  transaction after the ticket recompute, record `ready` when the ticket turned ready and
  `unready` when a recall reopened it (`madar_flow::map::from_kitchen`), `source = kitchen`,
  `by = actor.teller_id`, for the unit of that ticket's `order_id` / `round_id`.
- Till close: in `tills::handlers::close_till_inner`, where
  `kitchen::retire_unbumped_at_till_close` already runs for the branch's LAST open till,
  record ONE branch-scoped `till_close` event and refresh the branch's open units.
- Void / refund: `orders::handlers::void_order_inner` (~4633) and the path that sets
  `orders.status = 'refunded'` (a DB trigger: check `refunds/handlers.rs`) record `cancel`.
  `tickets::void_open_ticket_inner` cancels every round unit of the ticket;
  `void_ticket_line_inner` cancels a round whose last live line went
  (`flow::round_is_gone`).
- Taps: live `POST /order-flow/events` and replay op `ReplayOp::OrderFlowEvent`, both calling
  `tap_inner`. Request: `{ event_id, action: hand_over|reopen|close_all, unit_id?,
  track_token?, at }`. Authz: `orders:create` at the branch, or `open_tickets:update` for a
  round unit (waiters). Not a money op: a missing grant refuses, like a bump. It never
  refuses for state: an event that does not apply is stored and ignored; an event whose unit
  does not exist yet is stored and folded when the unit arrives. `sync/handlers.rs` needs
  the new variant in every exhaustive match (teller_id, label, device_hint, money_moved,
  required_permissions, dispatch ~1766, target-branch resolution ~2026).
- Reads: `GET /order-flow/live?branch_id=` (open units + mapped online orders, with the
  branch's threshold; dashboards), `GET /order-flow/units/by-order/{order_id}` or keys added
  to the order detail (steps with times and who: the fold's `history`),
  `GET /reports/order-flow/speed?branch_id=&from=&to=` (loads rows, calls
  `madar_flow::speed::report`), `GET /public/order-flow/{token}` (public, `PublicDb`
  resolver by `track_token`; returns order number, steps and times, item names; no phone,
  no customer name, no prices).
- Realtime: publish `order_flow.changed { unit_id, step }` on `Topic::Orders` after commit
  (nothing publishes on `orders` today). Free orgs have no stream: tills pull on their poll,
  the web polls `POLL_PREFIXES`.
- Capabilities: none added. Taps reuse `orders.create` / `open_tickets:update`; the switch is
  `PATCH /branches/{id}` (`branches:update`); the live view reads with `orders:read`; the
  speed report with the reports capability other reports use. Not plan-gated.

### 3.3 Tests to write (targeted binaries; the full suite was NOT to be run, disk)

Switch off changes nothing; counter sale enters and one tap hands over; kitchen last bump
sets ready; offline-rung replayed order enters and replayed taps are accepted out of order;
two tills converge; rounds flow until served, survive the charge, close all closes them; an
online order appears mapped; late at the branch threshold; till close closes leftovers;
void/refund cancels; reports unchanged with the switch on; an old client's requests and
responses unchanged (`tests/compat_contract_tests.rs`, `replay_current_fixture_test.rs`);
the public page leaks nothing personal; cross-org isolation; the feed invariants
(`tills_migration_tests::every_projection_source_table_has_emitter`,
`db_phase1_tests::sync_changes_type_is_madar_sync_all_types`, the projection gate test).

## 4. Stages 3 to 5, planned

3. **madar-core + bridge**: mirror `order_flow` rows (state type in `sync_rows`); outbox op
   `order_flow_event`; a projection that overlays pending local taps with
   `madar_flow::flow::apply` and synthesises a preparing unit for a sale or round rung
   offline that the server has not echoed yet (same `unit_id` derivation, so it dedups);
   online rows from the `delivery` mirror through `from_online`; the receipt's QR address
   from `ids::track_url` and the shop host the till already knows. New bridge methods need
   `bash tool/gen-bindings.sh` (codegen 2.13.0) and defaults in the test fakes.
4. **POS**: the strip on the Sell screen (new file; nothing when the switch is off or the
   queue is empty; must hold in `packages/features/order/test/sell_size_matrix.dart` with
   `MADAR_SIZES=full`), Queue › Orders beside Kitchen, "close all" after charging a bill,
   late colour, undo toast, the receipt QR and its switch.
5. **Dashboards** (web and Flutter): the two switches and the threshold in the branch
   dialog, the live view, steps on the order detail, the speed report; the public page at
   `/track/o/$token` in the web's order app beside the existing `/track/$id`.

## 5. Traps found while reading

- **T1. The feed catalogue functions are whole-body `CREATE OR REPLACE`s**
  (`sync_live_rows`, `sync_source_tables`, `sync_types`). Two feature branches that each
  re-create them will silently drop each other's rows when both migrations run. Four other
  features are being built in parallel (serve-split, combined-cats, menu-order, pagination):
  whoever merges second must re-create from the merged state.
- **T2.** There are TWO `ReplayOp` enums: the typed one in `MadarRust/src/sync/handlers.rs`
  and the envelope in `madar-shared/crates/madar-sync/src/replay.rs` (used by madar-core).
- **T3.** `open_ticket_rounds.id` is server-minted; only the round's `idempotency_key` is
  known to the till. Hence unit ids derive from the key (as kitchen ticket ids do,
  `madar_sync::kitchen::derive_kitchen_ticket_id`).
- **T4.** A delivery order has no `orders` row until finalize, and no kitchen ticket ever.
- **T5.** `delivery/staff.rs::set_status` clears all step timestamps but the landed one.
- **T6.** A replayed counter order never creates a kitchen ticket (`!actor.replay`,
  `orders/handlers.rs` ~3745), so for an offline-rung sale nothing will ever set `ready`:
  it is preparing until tapped. That is the intended behaviour here, not a gap to fix.
- **T7.** `/sync/replay` passes `Some(hub)`, so replayed ops do publish realtime events.
- **T8.** A full `/sync/pull` with no `types` returns every type, so released tills will
  receive `order_flow` rows. `deal_rule`, `customer` and `staff_drink` were added the same
  way; confirm in madar-core's apply path (stage 3) that an unknown type is stored or
  skipped, never an error, on the oldest supported build.
- **T9.** MadarRust queries are compile-time checked (`sqlx::query!`): the build needs a
  migrated database in `DATABASE_URL`, and `cargo sqlx prepare` needs sqlx-cli 0.8
  (`~/work/sqlx-0.8/bin` on the Linux box). Never `cargo fmt` in MadarRust or
  `madar/rust-core`; never `dart fix` in madar.
- **T10.** Machine-local, Linux box only (nothing to carry over): this session used a
  throwaway Postgres in RAM (`/dev/shm/order-flow-pg`, port 5471), stopped and removed at
  handoff, and shared cargo target dirs under `/home/apex/work/target-shared/<repo>`. On the
  Mac use the test cluster the repos' `CLAUDE.md` describe (port 5433), migrated to the
  branch.
- **T11.** A wasm built locally from this branch (`scripts/build-wasm.sh`, needs the pinned
  nightly, wasm-bindgen-cli 0.2.129 and binaryen's `wasm-opt`) is for testing the web
  dashboard only. `dist/` is git-ignored here; MadarDashboard must vendor the release
  artifacts of the tag, never this build.

## 6. Choices made without the owner (to list in the final report)

Online orders keep their own steps and are only read in the flow's words; undo for a short
time (toast 6 s, reopen offered for 30 min); anyone who can sell may tap, plus waiters for
rounds, no PIN; void / full refund cancels at once and is excluded from the speed figures;
the receipt QR is derived offline from the till's own key; waits are measured from payment,
fire time and acceptance. Mine in addition: no new capability and no plan gate; a tap on a
unit still preparing hands it over (it never waits for the kitchen); `out_for_delivery`
shows as ready, "on the way"; late in the speed report means handed over late (closed at
till close is counted apart); the dashboards' live view is read-only.
