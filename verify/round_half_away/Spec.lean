module
prelude
public import Init.Data.Int.DivMod
public import Init.Data.Int.Order
public import Trusted.MirSemantics

/-!
Specification of `madar_money::alloc::round_half_away(num: i128, den: i128) -> i128`.

SAFETY (no panic, no overflow, no undefined behaviour): for every pair of i128
arguments the captured MIR executes without a fault. This is not written here:
it is what `Trusted.MirSemantics.ProgramVerifiedV2` demands of every verified
body (`BodyVerifiedV2` = `WellFormedV2` for every valid entry query), and every
`+`, `-`, `/`, `%` in the body carries an overflow or division assert in MIR,
so a failing assert is a fault. TERMINATION: `property` also states
`¬ DivergesV2` for every valid entry query.

PROPERTY (`contract`): with `n`, `d` the signed values of the two arguments,
  d ≤ 0  →  result = 0
  d > 0  →  result = (2·max(n,0) + d) / (2·d)      over `Int`, floor division
which is the same as `q + (if 2r ≥ d then 1 else 0)` for `q = max(n,0) / d` and
`r = max(n,0) % d`. Division is on `Int` with a positive divisor, so `/` is
floor division.
-/

@[expose] public section

namespace Spec

open Trusted.MirAst Trusted.MirSemantics

/-- The mathematical result, over `Int` (no wrap-around anywhere). -/
def expectedInt (n d : Int) : Int :=
  if d ≤ 0 then 0 else (2 * (if n ≤ 0 then 0 else n) + d) / (2 * d)

/-- An i128 argument as MIR passes it: a signed 128-bit scalar. -/
def i128Val (x : BitVec 128) : Val :=
  .scalar ⟨.i128, true, x⟩

/-- The result as MIR returns it. The mathematical result always fits i128
(it is at most `n / d + 1` with `n < 2^127`; the `+1` needs `d ≥ 2`), and
the proof shows that, so `BitVec.ofInt` never wraps. -/
noncomputable def i128Result (n d : Int) : Val :=
  .scalar ⟨.i128, true, bvOfInt 128 (expectedInt n d)⟩

/-- For two i128 arguments `a` (num) and `b` (den), the returned value is
`expectedInt` of their signed values. -/
def contract : SafeContractV2 where
  behaviorPre := fun _ => True
  effects := EffectMaskV2.noAbort
  postReturn := fun q out =>
    ∀ a b : BitVec 128,
      q.args = [i128Val a, i128Val b] →
      out.ret = i128Result (bvToInt a) (bvToInt b)

/-- The program-wide property: body 0 (the selected unit) exists, satisfies
the contract for every valid entry query, and never diverges. -/
noncomputable def property (program : Program) : Prop :=
  ∃ body : Body,
    Trusted.MirSemantics.getElem? program.bodies 0 = some body ∧
    BodySatisfiesSafeContractV2 program 0 body contract ∧
    ∀ q : Query, ValidEntryArgsV2 body q →
      ¬ DivergesV2 (entryProgForBody program 0) q

/-- Safety has no extra caller precondition: the function is safe Rust and the
quantification is over every i128 pair. -/
noncomputable def specs : SpecsV2 := ⟨fun _ _ => True, property⟩

end Spec

end
