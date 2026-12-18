module
prelude
public import Expected
import Init.RCases
import Init.Omega
import Init.ByCases
import Init.Data.Int.DivMod.Lemmas
import Init.Data.Int.Lemmas
import Init.Data.Int.Order
import Anneal.MirWp

/-!
Proof of `Expected.claim` for `round_half_away`.

STATE (see README.md): everything below is proven EXCEPT `exec_post`, the
symbolic MIR execution of `Captured.body_0` (marked `-- SORRY`). Run with
`--allow-sorry-in-proof`; the receipt then says `TAINTED: sorry_in_proof`.

1. `Math.*`: the pure integer facts, proven: the new body's value equals
   `(2m + d) / (2d)` over `Int`, and it fits i128.
2. `args_inv`: a valid entry query has exactly two i128 scalar arguments, proven.
3. `exec_post`: for every valid entry query the body runs to the contract's
   post-condition. NOT PROVEN (see the comment on it for the exact plan).
4. `property` and `verify`: derived from `exec_post` through the audited
   adequacy theorems, proven.
-/

namespace Proof

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp

/-! ### 1. Pure arithmetic (no MIR) -/

namespace Math

/-- The new body's value over `Int`, for `den > 0` and `num ≥ 0`: the quotient
plus one when the remainder is at least half of `den`. -/
def bodyInt (m d : Int) : Int :=
  if m % d ≥ d - m % d then m / d + 1 else m / d

/-- `(2(qd + r) + d) div 2d = q + [2r ≥ d]` for `0 ≤ r < d`. -/
theorem bodyInt_eq (m d : Int) (hd : 0 < d) :
    bodyInt m d = (2 * m + d) / (2 * d) := by
  unfold bodyInt
  have hq : d * (m / d) + m % d = m := Int.mul_ediv_add_emod m d
  have hr0 : 0 ≤ m % d := Int.emod_nonneg _ (by omega)
  have hr1 : m % d < d := Int.emod_lt_of_pos _ hd
  generalize m / d = q at *
  generalize m % d = r at *
  have h2d : 0 < 2 * d := by omega
  have hmul : 2 * d * q = 2 * (d * q) := by rw [Int.mul_assoc]
  have hmul1 : 2 * d * (q + 1) = 2 * (d * q) + 2 * d := by rw [Int.mul_add, hmul]; omega
  split
  · exact ((Int.ediv_emod_unique (a := 2 * m + d) (b := 2 * d) (q := q + 1) (r := 2 * r - d) h2d).2
      ⟨by omega, by omega, by omega⟩).1.symm
  · exact ((Int.ediv_emod_unique (a := 2 * m + d) (b := 2 * d) (q := q) (r := 2 * r + d) h2d).2
      ⟨by omega, by omega, by omega⟩).1.symm

/-- The result is in `0 ≤ r < 2^127`, so `bvOfInt 128` is exact: `q + 1` needs
`r ≥ 1`, hence `d ≥ 2`, hence `q ≤ m / 2 < 2^126`. -/
theorem fits (m d : Int) (hm : 0 ≤ m) (hm2 : m < 2 ^ 127) (hd : 0 < d) :
    0 ≤ bodyInt m d ∧ bodyInt m d < 2 ^ 127 := by
  unfold bodyInt
  have hq : d * (m / d) + m % d = m := Int.mul_ediv_add_emod m d
  have hr0 : 0 ≤ m % d := Int.emod_nonneg _ (by omega)
  have hr1 : m % d < d := Int.emod_lt_of_pos _ hd
  have hq0 : 0 ≤ m / d := Int.ediv_nonneg hm (by omega)
  have hq1 : m / d ≤ m := Int.ediv_le_self d hm
  generalize m / d = q at *
  generalize m % d = r at *
  split
  · have hd2 : 2 ≤ d := by omega
    have : 2 * q ≤ d * q := Int.mul_le_mul_of_nonneg_right hd2 hq0
    omega
  · omega

end Math

/-! ### 2. Entry arguments -/

theorem scalar_inv (s : ScalarVal)
    (h : (match (if s.wf = true then some (MirTy.int s.width s.signed) else none) with
      | some vTy => vTy.beq (MirTy.int IntWidth.i128 true)
      | none => false) = true) : s = ⟨.i128, true, s.bits⟩ := by
  by_cases hw : s.wf = true
  · rw [ite_cond_eq_true _ _ (eq_true hw)] at h
    obtain ⟨w, sg, b⟩ := s
    cases w <;> cases sg <;> first | rfl | (simp [MirTy.beq, IntWidth.beq] at h)
  · rw [ite_cond_eq_false _ _ (eq_false hw)] at h
    cases h

theorem val_inv (v : Val) (h : checkValV2 v (MirTy.int .i128 true) = true) :
    ∃ b : BitVec 128, v = Spec.i128Val b := by
  cases v with
  | scalar s =>
    simp only [checkValV2, checkVal, Val.ty?] at h
    have e := scalar_inv s h
    exact ⟨s.bits, by rw [e]; rfl⟩
  | _ => simp [checkValV2, checkVal, Val.ty?] at h

/-- A query that passes `checkArgsMatchV2` against the two i128 parameters
carries exactly two i128 scalars. -/
theorem args_inv (args : List Val)
    (h : checkArgsMatchV2 args [MirTy.int .i128 true, MirTy.int .i128 true] = true) :
    ∃ a b : BitVec 128, args = [Spec.i128Val a, Spec.i128Val b] := by
  rcases args with _ | ⟨v1, _ | ⟨v2, _ | ⟨v3, rest⟩⟩⟩
  · simp [checkArgsMatchV2] at h
  · simp [checkArgsMatchV2] at h
  · simp only [checkArgsMatchV2, Bool.and_true, Bool.and_eq_true] at h
    obtain ⟨a, ha⟩ := val_inv v1 h.1
    obtain ⟨b, hb⟩ := val_inv v2 h.2
    exact ⟨a, b, by rw [ha, hb]⟩
  · simp [checkArgsMatchV2] at h

/-! ### 3. The captured body, executed symbolically -/

/-- For every valid entry query there is a fuel with `execProgV2` reaching the
contract's post-condition. -/
theorem exec_post (q : Query)
    (hv : ValidEntryArgsV2 Captured.body_0 q) :
    ∃ fuel : Nat, execProgV2 (entryProgForBody Captured.program 0) fuel q
      (Spec.contract.post q) := by
  -- SORRY (the one remaining): run `Captured.body_0` for symbolic `a b`.
  -- Done so far: `args_inv` gives `q.args = [i128Val a, i128Val b]`;
  -- `initStateV2_ok_of_admitted` (`BodyStaticAdmittedV2 .. = true` is `by decide`)
  -- gives the entry state; `Math.bodyInt_eq` and `Math.fits` give the value.
  -- Left: three MIR paths (b ≤ 0; r ≥ den - r; otherwise), about 60 steps on
  -- the longest, each needing a step lemma that discharges the scalar
  -- well-formedness check `truncateBits .i128 x == x` (a rewrite, not `rfl`),
  -- `evalBinOp` on signed i128 (`Anneal.MirWp.evalBinOp_cmp_eq/_add_eq/_sub_eq`),
  -- `sdiv`/`srem` against `Int.tdiv`/`Int.tmod`, the two assert pairs, and the
  -- `cmpMax` core call. See README.md, "Where it is stuck".
  sorry

/-! ### 4. The claim -/

theorem property : Spec.property Captured.program := by
  refine ⟨Captured.body_0, rfl, ?_, ?_⟩
  · exact (safeContract_soundness_of_execV2).2.1 Captured.program 0 Captured.body_0
      Spec.contract rfl (by decide) (fun q hv _ => exec_post q hv)
  · intro q hv hDiv
    obtain ⟨fuel, h⟩ := exec_post q hv
    exact (wellFormed_and_spec_of_execV2 _ q fuel _ h).2.1 hDiv

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, property⟩
  intro id body found
  cases id with
  | zero =>
      have same : Captured.program.bodies[0] = body := Option.some.inj found
      subst body
      refine ⟨found, by decide, ?_⟩
      intro q hv _
      obtain ⟨fuel, h⟩ := exec_post q hv
      exact (wellFormed_and_spec_of_execV2 _ q fuel _ h).1.1
  | succ id => cases found

end Proof
