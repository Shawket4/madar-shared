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

**Spec complete, proof unfinished.** Effort so far: about 1 hour, writing only
(the spec, the proof skeleton, the arithmetic lemma statements); the checker has
not been run on any of it yet. The MIR stepping lemmas are `sorry`, marked
`-- SORRY` with what remains (the design's estimate is 300 to 600 lines of
Lean). Owner asked to measure effort before writing more, so the proof stops
here until that measurement is read.

Until the proof is finished, the receipt says `TAINTED: sorry_in_proof`
(`taint_reasons == ["sorry_in_proof"]`). That is accepted. A tainted receipt
is not a proof.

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
