module
prelude
public import Expected
import Anneal.MirWp

/-!
Proof of `Expected.claim` for `round_half_away`.

STATE: the skeleton is complete; the MIR stepping lemmas are `sorry`
(search for `-- SORRY`). Run with `--allow-sorry-in-proof`; the receipt then
says `TAINTED: sorry_in_proof`.

PLAN (cargo anneal skill proof-scaling lists the tools):
1. `Math.*`: pure integer lemmas, independent of MIR (below, `sorry`-free
   except `bodyInt_eq` and `fits`, which are plain `omega`-able arithmetic
   once `q`, `r` are introduced).
2. `step_*`: run the captured body (`Captured.body_0`, 16 locals, a handful of
   basic blocks) symbolically for every pair of i128 values, with
   `Anneal.MirWp` / `Anneal.MirSymExec` (and `Anneal.BitVec` for the
   `BitVec 128` side conditions). Three paths: `den ≤ 0` returns 0;
   `r ≥ den - r` returns `q + 1`; otherwise `q`.
3. `Exec.*`: package the paths as `execProgV2 ... (contract.post q)`.
4. `verify`: unfold `Expected.claim` and feed the pieces to
   `safeContract_soundness_of_execV2` (property) and
   `wellFormed_and_spec_of_execV2` (safety + termination).
-/

namespace Proof

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp

/-! ### 1. Pure arithmetic (no MIR) -/

namespace Math

/-- The new body's value over `Int`, for `den > 0`: quotient plus one when the
remainder is at least half. -/
def bodyInt (n d : Int) : Int :=
  let n := max n 0
  let q := n / d
  let r := n % d
  if r ≥ d - r then q + 1 else q

/-- `(2(qd + r) + d) div 2d = q + [2r ≥ d]` for `0 ≤ r < d`. -/
theorem bodyInt_eq (n d : Int) (hd : 0 < d) :
    bodyInt n d = (2 * max n 0 + d) / (2 * d) := by
  unfold bodyInt
  simp only
  have hq : max n 0 = (max n 0 / d) * d + (max n 0 % d) := by
    have := Int.ediv_add_emod (max n 0) d
    omega
  have hr0 : 0 ≤ max n 0 % d := Int.emod_nonneg _ (by omega)
  have hr1 : max n 0 % d < d := Int.emod_lt_of_pos _ hd
  -- SORRY: finish with `Int.ediv_emod_unique` / `omega` over q and r;
  -- `omega` handles the two cases `r ≥ d - r` and `r < d - r` once
  -- `(2 * max n 0 + d) / (2 * d)` is rewritten to `q + 0/1` by
  -- `Int.ediv_eq_of_...` (about 10 lines).
  sorry

/-- The result fits i128, so `BitVec.ofInt 128` is exact: `q + 1` needs `r ≥ 1`
hence `d ≥ 2` hence `q ≤ (2^127 - 1) / 2`. -/
theorem fits (n d : Int) (hn : n < 2 ^ 127) (hd : 0 < d) :
    Spec.expectedInt n d < 2 ^ 127 := by
  -- SORRY: from `bodyInt_eq`; case `r ≥ d - r` gives `d ≥ 2` (since `r ≥ 1`),
  -- so `q + 1 ≤ n / 2 + 1 < 2^127`; otherwise `q ≤ n < 2^127`. `omega` after
  -- introducing `q`, `r`.
  sorry

end Math

/-! ### 2. The captured body, stepped symbolically

The two `step_*` statements below are PLACEHOLDERS (`True`): their real
statement is "running `Captured.body_0` from the entry state with arguments
`i128Val a`, `i128Val b` reaches `return` with `_0 = ...`", which can only be
written against the generated `Captured.body_0` once it is on screen (phase 2).
-/

/-- Returns 0 when the denominator is not positive. -/
theorem step_den_nonpos (a b : BitVec 128) (h : b.toInt ≤ 0) :
    True := by
  -- SORRY: MIR stepping, path bb0 -> bb1 -> return. Show: `_5 = _2`,
  -- `_4 = (_5 <= 0)` is true, `_0 := 0`, return. About 40 lines with
  -- `Anneal.MirSymExec`; `BitVec.sle` / `toInt_le` side condition from `h`.
  trivial

/-- The `den > 0` paths: no assert fails and the returned scalar equals
`Math.bodyInt`. -/
theorem step_den_pos (a b : BitVec 128) (h : 0 < b.toInt) :
    True := by
  -- SORRY: MIR stepping, five asserts to discharge (MIN/-1 and /0 for `/`
  -- and `%`: `b ≠ 0` and `¬ (a' = MIN ∧ b = -1)` since `b > 0`; subtraction
  -- `den - r` cannot overflow since `0 ≤ r < den`; `q + 1` cannot overflow
  -- since taken only when `r ≥ 1` hence `den ≥ 2`). Use `BitVec.sdiv` /
  -- `BitVec.srem` ↔ `Int.tdiv` / `Int.tmod` (equal to `/` and `%` on nonneg
  -- operands) from `Anneal.BitVec`. Largest piece of the proof: ~200 lines.
  trivial

/-! ### 3. Packaging as `execProgV2` -/

/-- For every valid entry query there is a fuel with `execProgV2` reaching
the contract's post-condition. -/
theorem exec_post (q : Query) (hv : ValidEntryArgsV2 (Captured.program.bodies[0]!) q) :
    ∃ fuel : Nat, execProgV2 (entryProgForBody Captured.program 0) fuel q
      (Spec.contract.post q) := by
  -- SORRY: from `hv` (via `checkArgsMatchV2` unfolding) obtain
  -- `q.args = [Spec.i128Val a, Spec.i128Val b]`, then case on `b.toInt ≤ 0`
  -- and use `step_den_nonpos` / `step_den_pos` / `Math.bodyInt_eq`. The fuel is
  -- a small constant (the body has no loop): about 12.
  sorry

/-! ### 4. The claim -/

theorem property : Spec.property Captured.program := by
  refine ⟨Captured.program.bodies[0]!, rfl, ?_, ?_⟩
  · -- SORRY: `(safeContract_soundness_of_execV2).2.1` with `exec_post`;
    -- the static-admission premise `BodyStaticAdmittedV2 _ _ = true` is `rfl`.
    sorry
  · -- SORRY: from `exec_post`, `(wellFormed_and_spec_of_execV2 _ q _ _ w).2.1`.
    sorry

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, property⟩
  intro id body found
  cases id with
  | zero =>
      have same : Captured.program.bodies[0] = body := Option.some.inj found
      subst body
      -- SORRY: `BodyVerifiedWithCallSafetyV2` unfolds on
      -- `programHasUnsafeCallV2 Captured.program`, which is `false` for this
      -- safe body (`rfl`/`decide`); then `BodyVerifiedV2` = static admission
      -- (`rfl`) + `WellFormedV2` from `wellFormed_and_spec_of_execV2` applied
      -- to `exec_post` with the `True` contract.
      sorry
  | succ id => cases found

end Proof
