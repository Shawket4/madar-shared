module
prelude
public import Expected
import Init.RCases
import Init.Omega
import Init.ByCases
import Init.Data.Int.DivMod.Lemmas
import Init.Data.Int.Lemmas
import Init.Data.Int.Order
import Init.Data.BitVec.Lemmas
import Anneal.MirWp
import Anneal.MirWp.V2StepShield
import Anneal.MirWp.ProofErgonomics


/-!
Proof of `Expected.claim` for `round_half_away` (complete, no `sorry`).

1. `Math.*`: the pure integer facts: the overflow-free body equals
   `(2m + d) / (2d)` over `Int`, and its result fits i128.
2. Helper lemmas on the model: `truncateBits .i128` is the identity, `decodeScalar`
   of an i128 is `bvToInt`, `evalBinOp` closed forms for i128 `div`/`rem`/`add`/`sub`
   and the comparisons, `cmpMax`, an assert step.
3. `run`: the captured MIR (`Captured.body_0`) is stepped for symbolic `a b`, with
   macros (`stepr`, `stepa`, `stepbin`, `stepsw`, `stepcore`, `stepassert`,
   `stepret`) over the `V2StepShield` step lemmas; three paths (den <= 0; the
   remainder at least half; otherwise).
4. `exec_post`, `property`, `verify`: derived through the audited adequacy theorems.
-/

namespace Proof
open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp

theorem tb128 (x : BitVec 128) : truncateBits .i128 x = x :=
  truncateBits_of_toNat_lt x.isLt

theorem check128 (x : BitVec 128) :
    checkValV2 (.scalar ⟨.i128, true, x⟩) (.int .i128 true) = true := by
  simp only [checkValV2, checkVal, Val.ty?, ScalarVal.wf, tb128, beq_self_eq_true]
  rfl

theorem dec128 (x : BitVec 128) : decodeScalar ⟨.i128, true, x⟩ = bvToInt x := by
  have h2 : Nat.pow 2 128 = 2 * Nat.pow 2 127 := by decide
  have hx := x.isLt
  unfold bvToInt
  by_cases h : 2 * x.toNat < Nat.pow 2 128
  · rw [if_pos h]
    exact decodeScalar_signed_of_lt_half (w := .i128) (by
      show x.toNat < Nat.pow 2 127
      omega)
  · rw [if_neg h]
    rw [decodeScalar_signed_of_ge_half (w := .i128) (by
      show Nat.pow 2 127 ≤ x.toNat
      omega) hx]
    show Int.negSucc (Nat.pow 2 128 - x.toNat - 1) = _
    rw [Int.negSucc_eq]
    have hx' : x.toNat < Nat.pow 2 128 := hx
    generalize Nat.pow 2 128 = M at *
    simp only [Int.ofNat_eq_natCast]
    omega

noncomputable def P : Program := entryProgForBody Captured.program 0

noncomputable def L0 (a b : BitVec 128) : List LocalSlot :=
  [liveUninitSlot (.int .i128 true), .immediate (some (Spec.i128Val a)), .immediate (some (Spec.i128Val b)),
   .dead, .dead, .dead, liveUninitSlot .never, .dead, .dead, .dead, .dead, .dead,
   liveUninitSlot .bool, liveUninitSlot .bool, liveUninitSlot .bool, liveUninitSlot .bool,
   .dead, .dead, .dead, liveUninitSlot .bool, liveUninitSlot .bool, liveUninitSlot .bool, liveUninitSlot .bool,
   .dead, .dead, .dead, .dead, .dead, .dead]

theorem hL0 (a b : BitVec 128) :
    initLocalsLoop Captured.body_0 [Spec.i128Val a, Spec.i128Val b] 0 Captured.body_0.locals = L0 a b := by
  unfold L0
  with_unfolding_all rfl

theorem wr_ok {L L' : List LocalSlot} {m : MemoryState} {k : LocalId} {ty : MirTy} {v : Val}
    {o : Option Val}
    (hc : checkValV2 v ty = true)
    (hg : Trusted.MirSemantics.getElem? L k = some (.immediate o))
    (hs : setElem? L k (.immediate (some v)) = some L') :
    writePlaceDestV2 L m (.local k) ty v = .ok (L', m) := by
  unfold writePlaceDestV2
  rw [hc]
  dsimp only
  rw [hg]
  dsimp only
  rw [hs]
  rfl

theorem tdiv_nn (l r : Int) (hl : 0 ≤ l) (hr : 0 < r) : intTdiv l r = l / r := by
  obtain ⟨m, rfl⟩ := Int.eq_ofNat_of_zero_le hl
  obtain ⟨n, rfl⟩ := Int.eq_ofNat_of_zero_le (Int.le_of_lt hr)
  rfl

theorem tmod_nn (l r : Int) (hl : 0 ≤ l) (hr : 0 < r) : intTmod l r = l % r := by
  obtain ⟨m, rfl⟩ := Int.eq_ofNat_of_zero_le hl
  obtain ⟨n, rfl⟩ := Int.eq_ofNat_of_zero_le (Int.le_of_lt hr)
  rfl

theorem ev_div (x y : BitVec 128) (hx : 0 ≤ decodeScalar ⟨.i128, true, x⟩) (hx2 : decodeScalar ⟨.i128, true, x⟩ < 2 ^ 127) (hy : 0 < decodeScalar ⟨.i128, true, y⟩) :
    evalBinOp .div (.scalar ⟨.i128, true, x⟩) (.scalar ⟨.i128, true, y⟩) =
      .ok (.scalar ⟨.i128, true, bvOfInt 128 (decodeScalar ⟨.i128, true, x⟩ / decodeScalar ⟨.i128, true, y⟩)⟩) := by
  unfold evalBinOp
  dsimp only
  rw [if_neg (by with_unfolding_all decide), if_neg (by with_unfolding_all decide)]
  generalize decodeScalar ⟨.i128, true, x⟩ = l at *
  generalize decodeScalar ⟨.i128, true, y⟩ = r at *
  unfold evalArithOp
  dsimp only
  have h1 : (true && r == 0) = false := by simp; omega
  have h2 : (true && true && (l == signedMinInt IntWidth.i128 && r == -1)) = false := by
    have : l ≠ signedMinInt IntWidth.i128 := by
      intro h; rw [h] at hx; revert hx; unfold signedMinInt; decide
    simp [this]
  rw [if_neg (by rw [h1]; exact Bool.noConfusion), if_neg (by rw [h2]; exact Bool.noConfusion)]
  rw [tdiv_nn l r hx hy, truncateScalar_signed_eq]
  have hq0 : 0 ≤ l / r := Int.ediv_nonneg hx (by omega)
  have hq1 : l / r ≤ l := Int.ediv_le_self r hx
  have hov : (decide (l / r < -2 ^ 127) || decide (l / r ≥ 2 ^ 127)) = false := by simp; omega
  dsimp only
  rw [hov]
  have hu : BinOp.div.isUnchecked = false := rfl
  have ho : BinOp.div.isOverflowing = false := rfl
  simp [tb128, hu, ho]

macro "omg" : tactic => `(tactic| ((try simp only [Int.ofNat_eq_natCast] at *); omega))

theorem pow127 : Nat.pow 2 127 = 170141183460469231731687303715884105728 := by decide
theorem pow128 : Nat.pow 2 128 = 340282366920938463463374607431768211456 := by decide

theorem bvToInt_range (x : BitVec 128) : -2 ^ 127 ≤ bvToInt x ∧ bvToInt x < 2 ^ 127 := by
  have hx : x.toNat < Nat.pow 2 128 := x.isLt
  unfold bvToInt
  rw [pow128] at hx ⊢
  by_cases h : 2 * x.toNat < 340282366920938463463374607431768211456
  · rw [if_pos h]
    omg
  · rw [if_neg h]
    omg

theorem bvToInt_ofInt (z : Int) (h1 : -2 ^ 127 ≤ z) (h2 : z < 2 ^ 127) :
    bvToInt (bvOfInt 128 z) = z := by
  cases z with
  | ofNat n =>
    have e := bvOfInt_ofNat_toNat 128 n
    rw [pow128] at e
    unfold bvToInt
    rw [pow128]
    have hn : n < 170141183460469231731687303715884105728 := by omg
    have e2 : (bvOfInt 128 (Int.ofNat n)).toNat = n := by
      rw [e]; exact Nat.mod_eq_of_lt (by omg)
    rw [e2]
    rw [if_pos (by omg)]
  | negSucc m =>
    have hm : m < Nat.pow 2 128 := by rw [pow128]; omg
    have e := bvOfInt_negSucc_toNat_of_lt 128 m hm
    unfold bvToInt
    rw [pow128] at e ⊢
    rw [e]
    rw [if_neg (by omg)]
    rw [Int.negSucc_eq]
    omg
theorem ev_rem (x y : BitVec 128) (hx : 0 ≤ decodeScalar ⟨.i128, true, x⟩) (hx2 : decodeScalar ⟨.i128, true, x⟩ < 2 ^ 127) (hy : 0 < decodeScalar ⟨.i128, true, y⟩) (hy2 : decodeScalar ⟨.i128, true, y⟩ < 2 ^ 127) :
    evalBinOp .rem (.scalar ⟨.i128, true, x⟩) (.scalar ⟨.i128, true, y⟩) =
      .ok (.scalar ⟨.i128, true, bvOfInt 128 (decodeScalar ⟨.i128, true, x⟩ % decodeScalar ⟨.i128, true, y⟩)⟩) := by
  unfold evalBinOp
  dsimp only
  rw [if_neg (by with_unfolding_all decide), if_neg (by with_unfolding_all decide)]
  generalize decodeScalar ⟨.i128, true, x⟩ = l at *
  generalize decodeScalar ⟨.i128, true, y⟩ = r at *
  unfold evalArithOp
  dsimp only
  have h1 : (true && r == 0) = false := by simp; omega
  have h2 : (true && true && (l == signedMinInt IntWidth.i128 && r == -1)) = false := by
    have : l ≠ signedMinInt IntWidth.i128 := by
      intro h; rw [h] at hx; revert hx; unfold signedMinInt; decide
    simp [this]
  rw [if_neg (by rw [h1]; exact Bool.noConfusion), if_neg (by rw [h2]; exact Bool.noConfusion)]
  rw [tmod_nn l r hx hy, truncateScalar_signed_eq]
  have hq0 : 0 ≤ l % r := Int.emod_nonneg _ (by omega)
  have hq1 : l % r < r := Int.emod_lt_of_pos _ hy
  have hov : (decide (l % r < -2 ^ 127) || decide (l % r ≥ 2 ^ 127)) = false := by simp; omega
  dsimp only
  rw [hov]
  have hu : BinOp.rem.isUnchecked = false := rfl
  have ho : BinOp.rem.isOverflowing = false := rfl
  simp [tb128, hu, ho]


theorem ev_sub (x y : BitVec 128) :
    evalBinOp .sub (.scalar ⟨.i128, true, x⟩) (.scalar ⟨.i128, true, y⟩) =
      .ok (.scalar ⟨.i128, true, bvOfInt 128 (decodeScalar ⟨.i128, true, x⟩ - decodeScalar ⟨.i128, true, y⟩)⟩) := by
  rw [evalBinOp_sub_eq, tb128]

theorem ev_add (x y : BitVec 128) :
    evalBinOp .add (.scalar ⟨.i128, true, x⟩) (.scalar ⟨.i128, true, y⟩) =
      .ok (.scalar ⟨.i128, true, bvOfInt 128 (decodeScalar ⟨.i128, true, x⟩ + decodeScalar ⟨.i128, true, y⟩)⟩) := by
  rw [evalBinOp_add_eq, tb128]


theorem dec_ofInt (z : Int) (h1 : -2 ^ 127 ≤ z) (h2 : z < 2 ^ 127) :
    decodeScalar ⟨.i128, true, bvOfInt 128 z⟩ = z := by
  rw [dec128, bvToInt_ofInt z h1 h2]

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

theorem check_unit : checkValV2 .unit .unit = true := rfl

theorem check_bool (x : Bool) : checkValV2 (.bool x) .bool = true := by
  simp only [checkValV2, checkVal, Val.ty?]
  rfl

theorem rv_binop {bl : List MirTy} {L L1 L2 : List LocalSlot} {m m1 m2 : MemoryState}
    {dst : MirTy} {op : BinOp} {lhs rhs : Operand} {lv rv res : Val} {vt : List VTableDesc}
    (hne : op ≠ BinOp.offset)
    (hl : evalPrimitiveOperandV2 bl L m lhs = .ok (lv, L1, m1))
    (hr : evalPrimitiveOperandV2 bl L1 m1 rhs = .ok (rv, L2, m2))
    (he : evalBinOp op lv rv = .ok res) :
    evalRvalueV2 bl L m dst (.binaryOp op lhs rhs) vt = .ok (res, L2, m2) := by
  cases op <;> first | (exact absurd rfl hne) | (unfold evalRvalueV2; simp only [hl, hr, he])

theorem cmp_eq (x y : BitVec 128) :
    evalBinOp .eq (.scalar ⟨.i128, true, x⟩) (.scalar ⟨.i128, true, y⟩) =
      .ok (.bool (decodeScalar ⟨.i128, true, x⟩ == decodeScalar ⟨.i128, true, y⟩)) :=
  (evalBinOp_cmp_eq .i128 true x y).1

theorem cmp_le (x y : BitVec 128) :
    evalBinOp .le (.scalar ⟨.i128, true, x⟩) (.scalar ⟨.i128, true, y⟩) =
      .ok (.bool (decide (decodeScalar ⟨.i128, true, x⟩ ≤ decodeScalar ⟨.i128, true, y⟩))) :=
  (evalBinOp_cmp_eq .i128 true x y).2.2.2.1

theorem cmp_ge (x y : BitVec 128) :
    evalBinOp .ge (.scalar ⟨.i128, true, x⟩) (.scalar ⟨.i128, true, y⟩) =
      .ok (.bool (decide (decodeScalar ⟨.i128, true, x⟩ ≥ decodeScalar ⟨.i128, true, y⟩))) :=
  (evalBinOp_cmp_eq .i128 true x y).2.2.2.2.2

macro "stepr" : tactic => `(tactic| (refine runsV2_step (s' := ?_) (by with_unfolding_all rfl) ?_; try dsimp only))

macro "stepw" : tactic => `(tactic| (
  refine wr_ok (o := ?o) ?hc ?g1 ?g2
  case hc => first | exact check128 _ | exact check_bool _ | exact check_unit
  case g1 => with_unfolding_all rfl
  case g2 => with_unfolding_all rfl))

macro "stepa" : tactic => `(tactic| (
  refine runsV2_step (evalStepV2_assign_local (l1 := ?l1) (l2 := ?l2) (m1 := ?m1) (m2 := ?m2) (v := ?v) (ty := ?ty) (hBody := by with_unfolding_all rfl)
    (hBB := by with_unfolding_all rfl) (hStmt := by with_unfolding_all rfl)
    (hTy := by with_unfolding_all rfl) ?hRv ?hW (by with_unfolding_all rfl)) ?rest
  case hRv => with_unfolding_all rfl
  case hW => stepw
  all_goals try (with_unfolding_all dsimp only)))

macro "stepbin" he:term : tactic => `(tactic| (
  refine runsV2_step (evalStepV2_assign_local (l1 := ?l1) (l2 := ?l2) (m1 := ?m1) (m2 := ?m2) (v := ?v) (ty := ?ty) (hBody := by with_unfolding_all rfl)
    (hBB := by with_unfolding_all rfl) (hStmt := by with_unfolding_all rfl)
    (hTy := by with_unfolding_all rfl) ?hRv ?hW (by with_unfolding_all rfl)) ?rest
  case hRv =>
    refine rv_binop (L1 := ?LL1) (lv := ?lv) (rv := ?rv) (m1 := ?mm1) (res := ?res) ?hn ?hl ?hr ?he
    case hn => exact fun h => nomatch h
    case hl => with_unfolding_all rfl
    case hr => with_unfolding_all rfl
    case he => exact $he
  case hW => stepw
  all_goals try (with_unfolding_all dsimp only)))

macro "stepsw" : tactic => `(tactic| (
  apply runsV2_switchInt_bool
  case hBody => with_unfolding_all rfl
  case hBB => with_unfolding_all rfl
  case hStmt => with_unfolding_all rfl
  case hLen => with_unfolding_all rfl
  case hTerm => with_unfolding_all rfl
  case hDiscr => with_unfolding_all rfl
  all_goals try (with_unfolding_all dsimp only)))

theorem bv0 : bvToInt (0#128) = 0 := by decide

theorem bvm1 : bvToInt (BitVec.ofNat 128 340282366920938463463374607431768211455) = -1 := by decide
theorem bvmin : bvToInt (BitVec.ofNat 128 170141183460469231731687303715884105728) = -2 ^ 127 := by decide
theorem bv1 : bvToInt (BitVec.ofNat 128 1) = 1 := by decide

theorem res_nonpos (a b : BitVec 128) (hb : bvToInt b ≤ 0) :
    Spec.i128Result (bvToInt a) (bvToInt b) = .scalar ⟨.i128, true, 0#128⟩ := by
  unfold Spec.i128Result Spec.expectedInt
  rw [if_pos hb]
  have : bvOfInt 128 0 = 0#128 := by decide
  rw [this]

theorem wp2_ok {bl : List MirTy} {L L' : List LocalSlot} {m : MemoryState} {k : LocalId} {ty : MirTy}
    {v : Val} {o : Option Val}
    (hres : resolvePlaceDestV2 bl L m ⟨k, []⟩ ty = .ok (.local k))
    (hc : checkValV2 v ty = true)
    (hg : Trusted.MirSemantics.getElem? L k = some (.immediate o))
    (hs : setElem? L k (.immediate (some v)) = some L') :
    writePlaceV2 bl L m ⟨k, []⟩ ty v = .ok (L', m) := by
  unfold writePlaceV2
  rw [hres]
  exact wr_ok hc hg hs

theorem cm_max (m : MemoryState) (x y : BitVec 128) :
    execCoreCallOpWithMemOutcome m (.cmpMax .i128 true)
      [(.int .i128 true, .scalar ⟨.i128, true, x⟩), (.int .i128 true, .scalar ⟨.i128, true, y⟩)]
      (.int .i128 true) =
    .ok (.scalar ⟨.i128, true,
      if decide (decodeScalar ⟨.i128, true, y⟩ < decodeScalar ⟨.i128, true, x⟩) then x else y⟩) m := by
  unfold execCoreCallOpWithMemOutcome
  have h1 : execAllocCoreCallOutcome m (.cmpMax .i128 true)
      [(.int .i128 true, .scalar ⟨.i128, true, x⟩), (.int .i128 true, .scalar ⟨.i128, true, y⟩)]
      (.int .i128 true) = none := by with_unfolding_all rfl
  rw [h1]
  dsimp only
  by_cases hc : decodeScalar ⟨.i128, true, y⟩ < decodeScalar ⟨.i128, true, x⟩
  · have hd : decide (decodeScalar ⟨.i128, true, y⟩ < decodeScalar ⟨.i128, true, x⟩) = true := decide_eq_true hc
    rw [if_pos hd]
    unfold execCoreCallWithMemOutcome
    dsimp only
    unfold execCoreContractOpOutcome
    dsimp only
    have hI : execCoreContractOpInfallible m (CoreCallOp.cmpMax IntWidth.i128 true)
        [(.int .i128 true, .scalar ⟨.i128, true, x⟩), (.int .i128 true, .scalar ⟨.i128, true, y⟩)]
        (.int .i128 true) = .ok (.scalar ⟨.i128, true, x⟩, m) := by
      unfold execCoreContractOpInfallible
      dsimp only
      rw [if_neg (by with_unfolding_all decide), if_pos hd]
    rw [hI]
    rfl
  · have hd : decide (decodeScalar ⟨.i128, true, y⟩ < decodeScalar ⟨.i128, true, x⟩) = false := decide_eq_false hc
    rw [if_neg (by rw [hd]; exact Bool.noConfusion)]
    unfold execCoreCallWithMemOutcome
    dsimp only
    unfold execCoreContractOpOutcome
    dsimp only
    have hI : execCoreContractOpInfallible m (CoreCallOp.cmpMax IntWidth.i128 true)
        [(.int .i128 true, .scalar ⟨.i128, true, x⟩), (.int .i128 true, .scalar ⟨.i128, true, y⟩)]
        (.int .i128 true) = .ok (.scalar ⟨.i128, true, y⟩, m) := by
      unfold execCoreContractOpInfallible
      dsimp only
      rw [if_neg (by with_unfolding_all decide), if_neg (by rw [hd]; exact Bool.noConfusion)]
    rw [hI]
    rfl

theorem step_assert {p : Program} {body : Body} {bb : BasicBlock} {d b i : Nat} {L L1 : List LocalSlot}
    {cm : CallerMemory} {m m1 : MemoryState} {cond : Operand} {expd bv : Bool} {msg : AssertKind}
    {tgt : BasicBlockId} {uw : UnwindAction}
    (hBody : Trusted.MirSemantics.getElem? p.bodies d = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks b = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = none)
    (hEnd : Nat.beq i bb.statements.length = true)
    (hTerm : bb.terminator = .assert cond expd msg tgt uw)
    (hc : evalPrimitiveOperandV2 body.locals L m cond = .ok (.bool bv, L1, m1))
    (hb : (bv == expd) = true) :
    evalStepV2 p (stateV2 (frameV2 d b i L) cm m) =
      .step (stateV2 (frameV2 d tgt 0 L1) cm m1) := by
  rw [evalStepV2_term hBody hBB hStmt hEnd (by rw [hTerm]; rfl)]
  unfold evalTerminatorV2
  rw [hTerm]
  dsimp only
  rw [hc]
  dsimp only
  rw [if_pos hb]
  rfl

macro "stepassert" tac:tacticSeq : tactic => `(tactic| (
  refine runsV2_step (s' := ?s) ?hs ?rest
  case hs =>
    refine step_assert (body := ?body) (bb := ?bb) (L1 := ?LL1) (m1 := ?mm1) (cond := ?cond) (expd := ?expd) (bv := ?bv) (msg := ?msg) (tgt := ?tgt) (uw := ?uw) ?a ?b ?c ?d ?e ?f ?hb
    case a => with_unfolding_all rfl
    case b => with_unfolding_all rfl
    case c => with_unfolding_all rfl
    case d => with_unfolding_all rfl
    case e => with_unfolding_all rfl
    case f => with_unfolding_all rfl
    case hb => $tac
  try dsimp only))

theorem step_core {p : Program} {body : Body} {bb : BasicBlock} {d b i : Nat} {L L1 L2 : List LocalSlot}
    {cm : CallerMemory} {m m1 m2 m3 : MemoryState} {op : CoreCallOp} {args : List Operand}
    {dst : Place} {target : BasicBlockId} {uw : UnwindAction} {dstTy : MirTy}
    {typedArgs : List (MirTy × Val)} {resVal : Val}
    (hBody : Trusted.MirSemantics.getElem? p.bodies d = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks b = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = none)
    (hLen : Nat.beq i bb.statements.length = true)
    (hTerm : bb.terminator = .coreCall op args dst (some target) uw)
    (hEmp : dst.projection.isEmpty = true)
    (hDstTy : Trusted.MirSemantics.getElem? body.locals dst.localId = some dstTy)
    (hArgs : evalArgOperandsV2 body.locals L m args = .ok (typedArgs, L1, m1))
    (hCall : execCoreCallOpWithMemOutcome m1 op typedArgs dstTy = .ok resVal m2)
    (hWr : writePlaceV2 body.locals L1 m2 dst dstTy resVal = .ok (L2, m3))
    (hAdm : coreCallOperandsAdmittedV2 L op args dst = true)
    (hVTab : execCoreCallOpWithVTablesOutcome body.vtables m1 op typedArgs dstTy =
      execCoreCallOpWithMemOutcome m1 op typedArgs dstTy) :
    evalStepV2 p (stateV2 (frameV2 d b i L) cm m) =
      .step (stateV2 (frameV2 d target 0 L2) cm m3) :=
  evalStepV2_coreCall_ok (f := frameV2 d b i L) (callers := []) hBody hBB hStmt hLen hTerm hEmp hDstTy
    hArgs hCall hWr hAdm hVTab

macro "stepcore" : tactic => `(tactic| (
  refine runsV2_step (s' := ?s) ?hs ?rest
  case hs =>
    refine step_core (body := ?body) (bb := ?bb) (L1 := ?LL1) (L2 := ?LL2) (m1 := ?mm1) (m2 := ?mm2) (m3 := ?mm3) (op := ?op) (args := ?args) (dst := ?dst) (target := ?target) (uw := ?uw) (dstTy := ?dstTy) (typedArgs := ?ta) (resVal := ?rv) ?a1 ?a2 ?a3 ?a4 ?a5 ?a6 ?a7 ?a8 ?a9 ?a10 ?a11 ?a12
    case a1 => with_unfolding_all rfl
    case a2 => with_unfolding_all rfl
    case a3 => with_unfolding_all rfl
    case a4 => with_unfolding_all rfl
    case a5 => with_unfolding_all rfl
    case a6 => with_unfolding_all rfl
    case a7 => with_unfolding_all rfl
    case a8 => with_unfolding_all rfl
    case a9 => exact cm_max _ _ _
    case a10 =>
      refine wp2_ok (o := ?oo) ?r ?c ?g ?s2
      case r => with_unfolding_all rfl
      case c => first | exact check128 _ | exact check_bool _
      case g => with_unfolding_all rfl
      case s2 => with_unfolding_all rfl
    case a11 => with_unfolding_all rfl
    case a12 => with_unfolding_all rfl
  try dsimp only))

noncomputable def Post (a b : BitVec 128) (out : TerminalOut) : Prop :=
  ∃ c : CallerMemory, out = .returned ⟨Spec.i128Result (bvToInt a) (bvToInt b), c⟩

macro "stepret" : tactic => `(tactic| (
  refine runsV2_done (out := ?out) ?hd ?hp
  case hd =>
    refine evalStepV2_return_ok (body := ?body) (bb := ?bb) (retTy := ?rt) (retVal := ?rv) ?a ?b ?c ?d ?e ?f ?g ?h ?i ?j ?k (hNoRaw := ?nr) (hNoDyn := ?nd)
    all_goals try with_unfolding_all rfl))


set_option maxRecDepth 8000 in
theorem run (a b : BitVec 128) (m : MemoryState) (cm : CallerMemory) :
    RunsV2 P (Post a b) (stateV2 (frameV2 0 0 0 (L0 a b)) cm m) := by
  unfold P L0
  stepr; stepr; stepr
  stepa
  stepbin (cmp_le _ _)
  stepsw
  · intro h
    stepr; stepa; stepr; stepr; stepr
    stepret
    simp only [tb128, dec128, bv0, decide_eq_true_eq] at h
    exact ⟨_, by rw [tb128, res_nonpos a b h]⟩
  · intro h
    have hpos : 0 < bvToInt b := by
      simp only [tb128, dec128, bv0, decide_eq_false_iff_not] at h
      omega
    stepr; stepa; stepr; stepr; stepr; stepr; stepa
    stepcore
    generalize hM : (if decide (decodeScalar ⟨.i128, true, truncateBits .i128 0#128⟩ < decodeScalar ⟨.i128, true, a⟩) = true then a else truncateBits .i128 0#128) = M
    have hMv : bvToInt M = (if bvToInt a ≤ 0 then 0 else bvToInt a) := by
      rw [← hM]
      simp only [tb128, dec128, bv0]
      by_cases hc : 0 < bvToInt a
      · rw [if_pos (decide_eq_true hc), if_neg (by omega)]
      · rw [if_neg (by simp; omega), if_pos (by omega)]; exact bv0
    stepr; stepr; stepr; stepa; stepr; stepa
    stepbin (cmp_eq _ _)
    stepassert (simp only [tb128, dec128, bv0]; simp; omega)
    stepbin (cmp_eq _ _)
    stepbin (cmp_eq _ _)
    stepbin rfl
    stepassert (simp only [tb128, dec128, bv0, bvm1, bvmin]; simp; omega)
    have hM0 : 0 ≤ bvToInt M := by rw [hMv]; split <;> omega
    have hMa := bvToInt_range a
    have hMb := bvToInt_range b
    have hM1 : bvToInt M < 2 ^ 127 := by rw [hMv]; split <;> omega
    stepbin (ev_div _ _ (by rw [dec128]; exact hM0) (by rw [dec128]; exact hM1) (by rw [dec128]; exact hpos))
    stepr; stepr; stepr; stepr; stepa; stepr; stepa
    stepbin (cmp_eq _ _)
    stepassert (simp only [tb128, dec128, bv0, bvm1, bvmin]; simp; omega)
    stepbin (cmp_eq _ _)
    stepbin (cmp_eq _ _)
    stepbin rfl
    stepassert (simp only [tb128, dec128, bv0, bvm1, bvmin]; simp; omega)
    stepbin (ev_rem _ _ (by rw [dec128]; exact hM0) (by rw [dec128]; exact hM1) (by rw [dec128]; exact hpos) (by rw [dec128]; exact hMb.2))
    stepr; stepr; stepr; stepr; stepa; stepr; stepr; stepa; stepr; stepa
    stepbin (ev_sub _ _)
    stepr; stepr
    stepbin (cmp_ge _ _)
    have hr0 : 0 ≤ bvToInt M % bvToInt b := Int.emod_nonneg _ (by omega)
    have hr1 : bvToInt M % bvToInt b < bvToInt b := Int.emod_lt_of_pos _ hpos
    have hq0 : 0 ≤ bvToInt M / bvToInt b := Int.ediv_nonneg hM0 (by omega)
    have hq1 : bvToInt M / bvToInt b ≤ bvToInt M := Int.ediv_le_self _ hM0
    have hR : bvToInt (bvOfInt 128 (bvToInt M % bvToInt b)) = bvToInt M % bvToInt b :=
      bvToInt_ofInt _ (by omega) (by omega)
    have hS : bvToInt (bvOfInt 128 (bvToInt b - bvToInt M % bvToInt b)) = bvToInt b - bvToInt M % bvToInt b :=
      bvToInt_ofInt _ (by omega) (by omega)
    have hQ : bvToInt (bvOfInt 128 (bvToInt M / bvToInt b)) = bvToInt M / bvToInt b :=
      bvToInt_ofInt _ (by omega) (by omega)
    have hE : Spec.expectedInt (bvToInt a) (bvToInt b) = Math.bodyInt (bvToInt M) (bvToInt b) := by
      unfold Spec.expectedInt
      rw [if_neg (by omega), ← Math.bodyInt_eq _ _ hpos, hMv]
    stepsw
    · intro hc
      simp only [dec128, hR, hS, hQ, decide_eq_true_eq] at hc
      stepr; stepr; stepr; stepa
      stepbin (ev_add _ _)
      stepr; stepr
      stepr; stepr; stepr; stepr; stepr
      stepret
      unfold Post
      refine ⟨?cc, ?eq⟩
      case eq =>
        simp only [dec128, hQ, tb128, bv1]
        unfold Spec.i128Result
        rw [hE]
        unfold Math.bodyInt
        rw [if_pos (by omega)]
    · intro hc
      simp only [dec128, hR, hS, hQ, decide_eq_false_iff_not] at hc
      stepr; stepr; stepa
      stepr
      stepr; stepr; stepr; stepr; stepr
      stepret
      unfold Post
      refine ⟨?cd, ?eq⟩
      case eq =>
        simp only [dec128]
        unfold Spec.i128Result
        rw [hE]
        unfold Math.bodyInt
        rw [if_neg (by omega)]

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

theorem post_imp (q : Query) (a b : BitVec 128) (hq : q.args = [Spec.i128Val a, Spec.i128Val b])
    (out : TerminalOut) (h : Post a b out) : Spec.contract.post q out := by
  obtain ⟨c, rfl⟩ := h
  show ∀ a' b' : BitVec 128, q.args = [Spec.i128Val a', Spec.i128Val b'] →
    Spec.i128Result (bvToInt a) (bvToInt b) = Spec.i128Result (bvToInt a') (bvToInt b')
  intro a' b' hq'
  rw [hq] at hq'
  injection hq' with h1 h2
  injection h2 with h3 h4
  have e1 : a = a' := by injection h1 with e; injection e
  have e2 : b = b' := by injection h3 with e; injection e
  rw [e1, e2]

/-- For every valid entry query there is a fuel with `execProgV2` reaching the
contract's post-condition. -/
theorem exec_post (q : Query)
    (hv : ValidEntryArgsV2 Captured.body_0 q) :
    ∃ fuel : Nat, execProgV2 (entryProgForBody Captured.program 0) fuel q
      (Spec.contract.post q) := by
  obtain ⟨a, b, hq⟩ := args_inv q.args hv.2.1
  have hInit := initStateV2_ok_of_admitted (p := entryProgForBody Captured.program 0) (q := q)
    (body := Captured.body_0) rfl (by decide) hv
  rw [hq, hL0] at hInit
  have hRuns := run a b (entryMemoryForArgsV2 q.callerMem
    ((Captured.body_0.locals.drop 1).take Captured.body_0.argumentCount) [Spec.i128Val a, Spec.i128Val b]) q.callerMem
  obtain ⟨fuel, hf⟩ := execProgV2_of_runsV2 (post := Spec.contract.post q) hInit
    (runsV2_of_post_imp (fun out h => post_imp q a b hq out h) hRuns)
  exact ⟨fuel, hf⟩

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
