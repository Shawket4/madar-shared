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

**Proven, no `sorry`.** `Proof.verify : Expected.claim` is a complete Lean proof of
the safety, termination and the property in `Spec.lean` for every pair of i128
arguments (about 640 lines). Pinned `cargo-anneal 0.2.0-alpha.18`, Lean 4.35.0.

Effort, measured with `date` on 2026-12-19: about 50 minutes of wall time in total
(00:09 to 00:57, including the 6 minute toolchain setup): the first 25 minutes
for the spec fixes, arithmetic lemmas, the entry-argument inversion and
`property`/`verify` from `exec_post`; the next 25 for the MIR execution. The earlier
estimate of 6 to 10 hours for the MIR execution was far too high: the step
macros below made each MIR statement one line.

Local receipt (this box has no sandbox, so it carries `unsandboxed_elaboration`
and nothing else): `tainted_selected_unit_verified`, `taint_reasons ==
["unsandboxed_elaboration"]`, axioms `[Classical.choice, Quot.sound, propext]`,
5719 replayed kernel declarations, 0 `sorry`. The hosted weekly job on
`ubuntu-24.04` is sandboxed, so its receipt is untainted, and the workflow now
fails on any taint.

How the proof is built (`Proof.lean`):

1. `Math.bodyInt_eq`, `Math.fits`: over `Int`, `(if m % d >= d - m % d then m / d + 1 else m / d) = (2m + d) / (2d)`,
   and the result is in `[0, 2^127)` for `0 <= m < 2^127`, `d > 0` (`q + 1` needs `r >= 1`,
   hence `d >= 2`, hence `q < 2^126`).
2. Model lemmas: `truncateBits .i128` is the identity; `decodeScalar` of an i128 is
   `bvToInt`; `bvToInt (bvOfInt 128 z) = z` in range; closed forms of `evalBinOp`
   for i128 `div`/`rem` (non-negative operands, `Int.tdiv/tmod` = `/`,`%`), `add`,
   `sub`, the comparisons; the `cmpMax` core call; an `assert` step.
3. `run`: the captured MIR is stepped for symbolic `a b` with macros over the
   `V2StepShield` step lemmas (`stepr`, `stepa`, `stepbin`, `stepsw`, `stepcore`,
   `stepassert`, `stepret`); the scalar well-formedness check that blocked `rfl`
   is discharged by `tb128`/`check128`. Three paths: `den <= 0`; the remainder at
   least half; otherwise.
4. `exec_post`, `property`, `verify`: derived through the audited adequacy
   theorems (`safeContract_soundness_of_execV2`, `wellFormed_and_spec_of_execV2`).

Fast local loop (about 10 s per file): compile `Captured`, `Spec`, `Expected`,
`Proof` directly with the bundled `lean`
(`~/.cache/anneal/toolchain/*/lean/bin/lean`) and
`LEAN_PATH=<toolchain>/lean/lib/lean:<toolchain>/share/anneal/prebuilt/lib:<out dir>`,
using the files from `cargo anneal verify --artifacts <dir>`; the full verify (about 2 min
of work, longer when the box is busy) only for the final receipt.

## Run it locally

```sh
cargo install cargo-anneal --version "=0.2.0-alpha.18" --locked
cargo anneal setup --clear-old < /dev/null          # about 909 MB, cached
cargo anneal verify \
  --request verify/round_half_away/request.json \
  --receipt-out receipt.json \
  --allow-unsandboxed-elaboration                   # only on a machine without a sandbox; the receipt is then tainted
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
