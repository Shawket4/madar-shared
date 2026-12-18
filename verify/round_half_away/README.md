# verify/round_half_away

A machine-checked proof target for `madar_money::alloc::round_half_away`
(`crates/madar-money/src/alloc.rs`), using
[cargo-anneal](https://github.com/google/anneal), pinned to
**`0.2.0-alpha.18`** (alpha versions ship weekly; bump only by hand, in
`.github/workflows/anneal.yml`).

## What is specified (`Spec.lean`)

For every `num`, `den` in i128:

- **Safety**: the function never panics, never overflows, has no undefined
  behaviour. (Anneal demands this of every verified body: every `+ - / %`
  carries an overflow or divide-by-zero assert in MIR, and a failing assert is
  a fault.)
- **Termination**: it never diverges.
- **Property**:
  - `den <= 0` gives `0`;
  - `den > 0` gives `(2 * max(num, 0) + den) / (2 * den)` over mathematical
    integers (floor division), which equals `q + (if 2r >= den then 1 else 0)`
    for `q = max(num,0) / den`, `r = max(num,0) % den`.

The Rust body is deliberately the overflow-free form (`q`, `r`, `r >= den - r`),
not `2 * num + den`, which overflowed past `num` about 8.5e37.

## State

**Spec complete and compiling; proof 1 `sorry` away from done.** Effort: about
2.5 hours of checker-driven work on 2026-12-19 (the first time the checker ran
on any of it; the earlier skeleton did not compile: the Spec lacked `Int`
division imports and used names that do not exist, and `Proof.lean` had
placeholder `True` lemmas). Pinned `cargo-anneal 0.2.0-alpha.18`, Lean 4.35.0.

Local receipt (this box has no sandbox, so it is also `unsandboxed_elaboration`):
`tainted_selected_unit_verified`, taints `sorry_in_proof` (exactly one
declaration, `Proof.exec_post`) and `unsandboxed_elaboration`; axioms
`[propext, sorryAx]`; about 80 s per verify run.

Proven (no `sorry`):

- `Math.bodyInt_eq`: for `d > 0`, `(if m % d >= d - m % d then m / d + 1 else m / d) = (2m + d) / (2d)`
  over `Int` (no precondition on `m`).
- `Math.fits`: for `0 <= m < 2^127`, `d > 0` the result is in `[0, 2^127)`, so
  the spec's `bvOfInt 128` never wraps: `q + 1` needs `r >= 1`, hence `d >= 2`,
  hence `q < 2^126`.
- `args_inv`: a query that passes `checkArgsMatchV2` against the two i128
  parameters is exactly `[i128Val a, i128Val b]`.
- `property` and `verify` (the whole `Expected.claim`: `UnitTheoremV2`, the
  contract, termination, `BodyVerifiedV2`) are derived from `exec_post` through
  the audited adequacy theorems (`safeContract_soundness_of_execV2`,
  `wellFormed_and_spec_of_execV2`).

### Where it is stuck: `Proof.exec_post`

`exec_post q (hv : ValidEntryArgsV2 body_0 q) : ∃ fuel, execProgV2 P fuel q (contract.post q)`:
run the captured MIR (`capture/Captured.lean`, 12 basic blocks, 29 locals) for
symbolic `a b : BitVec 128`. No spec weakening was needed; the spec is right
for the shipped code (the capture has `overflowChecks := false`, so `den - r`
and `q + 1` wrap in the model, and the proof must show they do not, which
`Math.fits` supplies).

What was tried and learned:

1. `refine runsV2_step (s' := ?_) (by with_unfolding_all rfl) ?_` repeated
   steps the entry state through `storageLive`, `storageLive`, `storageLive`
   (3 steps) and then stops: the 4th statement `_5 = copy _2` is an `assign`,
   whose `writePlaceDestV2` first checks `checkValV2 val ty`, which for a scalar
   is `truncateBits .i128 bits == bits` on SYMBOLIC `bits`. That is a rewrite
   (`truncateBits` of a 128-bit vector is the identity), not a defeq, so `rfl`
   is stuck. Every later assign hits the same wall, plus `evalBinOp` on signed
   i128 (`evalBinOp_cmp_eq/_add_eq/_sub_eq` exist in `Anneal.MirWp.Scalars`; div
   and rem need `intTdiv/intTmod` against `Int./`,`%` on non-negative operands),
   the two `assert` pairs (`/0`, `MIN/-1`), the `cmpMax` core call, a
   `switchInt` on a computed bool (twice), and the return with
   `deallocateFrameLocalsV2`.
2. `simp [evalStepV2, evalStatementV2, ...]` unfolds the whole body and leaves
   `getElem?` terms stuck; not usable as an interpreter without a curated
   simp set.
3. The intended route (`V2StepShield.lean`) is per-statement lemmas
   (`evalStepV2_assign_local` takes `hRv`, `hW`, `hHaz`; `evalStepV2_storageLive`,
   `_storageDead`, `evalStepV2_coreCall_ok`, `evalStepV2_return_entry_ok`,
   `runsV2_switchInt_bool`) with the state written as explicit
   `stateV2 (frameV2 0 b i L) cm m`. `hW` is proven by
   `unfold writePlaceDestV2; rw [checkValV2_i128 x]`, the one missing helper.
   `initStateV2_ok_of_admitted` gives the entry state; `BodyStaticAdmittedV2 .. = true`
   is `by decide` (works).

Estimate of what remains: about 6 to 10 more hours: (a) four small helper lemmas
(`checkValV2` of an i128/bool scalar; `decodeScalar ⟨.i128,true,x⟩ = bvToInt x`;
`truncateBits .i128 x = x`; `bvToInt (bvOfInt 128 z) = z` in range), (b) about 25
distinct assign/assert/switch steps over three paths (den <= 0: 11 steps; the
other two: about 60 each, sharing a prefix of about 50), each a few lines once the
helpers exist, (c) the `cmpMax` and return-memory side conditions.

Local fast loop that made the above cheap (about 1 s per file): compile `Captured`,
`Spec`, `Expected`, `Proof` directly with the bundled `lean`
(`~/.cache/anneal/toolchain/*/lean/bin/lean`) and
`LEAN_PATH=<toolchain>/lean/lib/lean:<toolchain>/share/anneal/prebuilt/lib:<out dir>`,
using the files from `cargo anneal verify --artifacts <dir>`; the full verify only
for the final receipt (it rebuilds the theory every time when unsandboxed).

Until the proof is finished, the receipt says `TAINTED: sorry_in_proof`
(`taint_reasons == ["sorry_in_proof"]`). That is accepted by the workflow. A tainted
receipt is not a proof.

## Run it locally

```sh
cargo install cargo-anneal --version "=0.2.0-alpha.18" --locked
cargo anneal setup --clear-old < /dev/null          # about 909 MB, cached
cargo anneal verify \
  --request verify/round_half_away/request.json \
  --receipt-out receipt.json \
  --allow-sorry-in-proof                            # while the proof is unfinished
```

Exit `0` is verified. On a machine whose kernel has no Landlock ABI >= 3 and no
unprivileged user namespaces, anneal refuses to elaborate; the weekly job runs on
`ubuntu-24.04` for that reason. Use `--artifacts <dir>` to keep
`capture/Captured.lean` and `generated/Expected.lean` when writing the proof.

## Scope

`request.json` selects the one unit `round_half_away`, edition 2021, `cfg: []`
(so the `#[cfg(test)]` module drops out). It reads the source in place and never
touches shipped binaries: nothing in `crates/` is built or changed by it.
It is not a PR gate; `.github/workflows/anneal.yml` runs it weekly and on demand.

`average_ticket` is next once `div_euclid` is modelled; `split` follows once
closures are modelled.
