#ifndef BIQUAD_REWRITES_TD
#define BIQUAD_REWRITES_TD

include "mlir/IR/PatternBase.td"
include "BiquadDialect.td"

// Unimodular cancellation: R_core^-1(R_core(x)) -> x  and  R_core(R_core^-1(x)) -> x
def FoldRCoreInvScale : Pat<(Biquad_RCoreInvOp (Biquad_RCoreScaleOp $x)), (replaceWithValue $x)>;
def FoldRCoreScaleInv : Pat<(Biquad_RCoreScaleOp (Biquad_RCoreInvOp $x)), (replaceWithValue $x)>;

// Klein-4 Galois involutions: sigma_phi^2(x) -> x  and  sigma_sqrt2^2(x) -> x
def FoldGaloisPhiInvolution   : Pat<(Biquad_GaloisPhiOp (Biquad_GaloisPhiOp $x)), (replaceWithValue $x)>;
def FoldGaloisSqrt2Involution : Pat<(Biquad_GaloisSqrt2Op (Biquad_GaloisSqrt2Op $x)), (replaceWithValue $x)>;

// Symplectic linking cancellation: L_AB^-1(L_AB(f)) -> f  and  L_AB(L_AB^-1(f)) -> f
def FoldUnlinkLink : Pat<(Biquad_UnlinkABOp (Biquad_LinkABOp $f)), (replaceWithValue $f)>;
def FoldLinkUnlink : Pat<(Biquad_LinkABOp (Biquad_UnlinkABOp $f)), (replaceWithValue $f)>;

#endif // BIQUAD_REWRITES_TD
