#ifndef BIQUAD_DIALECT_TD
#define BIQUAD_DIALECT_TD

include "mlir/IR/DialectBase.td"
include "mlir/IR/AttrTypeBase.td"
include "mlir/IR/OpBase.td"
include "mlir/Interfaces/InferTypeOpInterface.td"
include "mlir/Interfaces/SideEffectInterfaces.td"

//===----------------------------------------------------------------------===//
// Dialect Definition
//===----------------------------------------------------------------------===//

def Biquad_Dialect : Dialect {
  let name = "biquad";
  let summary = "Exact zero-float Z[phi, sqrt(2)] algebraic and G(n)+ shtuka dialect";
  let cppNamespace = "::mlir::biquad";
  let useDefaultTypePrinterParser = 1;
}

class Biquad_Type<string name, string typeMnemonic, list<Trait> traits = []>
    : TypeDef<Biquad_Dialect, name, traits> {
  let mnemonic = typeMnemonic;
}

class Biquad_Op<string mnemonic, list<Trait> traits = []>
    : Op<Biquad_Dialect, mnemonic, traits>;

//===----------------------------------------------------------------------===//
// First-Class Algebraic Types (Zero Floating-Point Types Permitted)
//===----------------------------------------------------------------------===//

def Biquad_RingType : Biquad_Type<"Ring", "ring"> {
  let summary = "Exact 4-tuple element (a, b, c, d) in Z[phi, sqrt(2)] with fixed integer bitwidth";
  let parameters = (ins "unsigned":$bitWidth);
  let assemblyFormat = "`<` $bitWidth `>`";
}

def Biquad_FracType : Biquad_Type<"Frac", "frac"> {
  let summary = "Exact ZFractional4 element in K = Q(phi, sqrt(2)) with positive integer denominator";
  let parameters = (ins "unsigned":$bitWidth);
  let assemblyFormat = "`<` $bitWidth `>`";
}

def Biquad_FiberType : Biquad_Type<"Fiber", "fiber"> {
  let summary = "Rank-4 symplectic Clifford-torus fiber over Z[phi, sqrt(2)]";
  let parameters = (ins "unsigned":$bitWidth);
  let assemblyFormat = "`<` $bitWidth `>`";
}

//===----------------------------------------------------------------------===//
// Core Ring, Symplectic & Stage 5 Compaction Operations
//===----------------------------------------------------------------------===//

def Biquad_MakeOp : Biquad_Op<"make", [Pure]> {
  let summary = "Pack 4 exact integer lanes (a, b, c, d) into a !biquad.ring<W> element";
  let arguments = (ins AnySignlessInteger:$a, AnySignlessInteger:$b,
                       AnySignlessInteger:$c, AnySignlessInteger:$d);
  let results = (outs Biquad_RingType:$result);
  let assemblyFormat = "$a `,` $b `,` $c `,` $d attr-dict `:` functional-type(operands, results)";
}

def Biquad_ExtractOp : Biquad_Op<"extract", [Pure]> {
  let summary = "Unpack a !biquad.ring<W> element into 4 exact integer lanes (a, b, c, d)";
  let arguments = (ins Biquad_RingType:$input);
  let results = (outs AnySignlessInteger:$a, AnySignlessInteger:$b,
                      AnySignlessInteger:$c, AnySignlessInteger:$d);
  let assemblyFormat = "$input attr-dict `:` functional-type(operands, results)";
}

def Biquad_AddOp : Biquad_Op<"add", [Pure, Commutative, SameOperandsAndResultType]> {
  let summary = "Exact component-wise addition in Z[phi, sqrt(2)]";
  let arguments = (ins Biquad_RingType:$lhs, Biquad_RingType:$rhs);
  let results = (outs Biquad_RingType:$result);
  let assemblyFormat = "$lhs `,` $rhs attr-dict `:` type($result)";
}

def Biquad_SubOp : Biquad_Op<"sub", [Pure, SameOperandsAndResultType]> {
  let summary = "Exact component-wise subtraction in Z[phi, sqrt(2)]";
  let arguments = (ins Biquad_RingType:$lhs, Biquad_RingType:$rhs);
  let results = (outs Biquad_RingType:$result);
  let assemblyFormat = "$lhs `,` $rhs attr-dict `:` type($result)";
}

def Biquad_MulOp : Biquad_Op<"mul", [Pure, Commutative]> {
  let summary = "Exact multiplication in Z[phi, sqrt(2)] (lowers to 9-mul nested Karatsuba)";
  let arguments = (ins Biquad_RingType:$lhs, Biquad_RingType:$rhs);
  let results = (outs Biquad_RingType:$result);
  let assemblyFormat = "$lhs `,` $rhs attr-dict `:` functional-type(operands, results)";
}

def Biquad_RCoreScaleOp : Biquad_Op<"r_core_scale", [Pure, SameOperandsAndResultType]> {
  let summary = "Unimodular inflation by R_core = phi^8 = 13 + 21*phi (0-DSP Fibonacci shift-add)";
  let arguments = (ins Biquad_RingType:$input);
  let results = (outs Biquad_RingType:$result);
  let assemblyFormat = "$input attr-dict `:` type($result)";
}

def Biquad_RCoreInvOp : Biquad_Op<"r_core_inv", [Pure, SameOperandsAndResultType]> {
  let summary = "Unimodular deflation by R_core^-1 = phi^-8 = 34 - 21*phi (0-DSP Fibonacci shift-add)";
  let arguments = (ins Biquad_RingType:$input);
  let results = (outs Biquad_RingType:$result);
  let assemblyFormat = "$input attr-dict `:` type($result)";
}

def Biquad_GaloisPhiOp : Biquad_Op<"galois_phi", [Pure, SameOperandsAndResultType]> {
  let summary = "Involutive Galois automorphism sigma_phi : phi -> 1 - phi";
  let arguments = (ins Biquad_RingType:$input);
  let results = (outs Biquad_RingType:$result);
  let assemblyFormat = "$input attr-dict `:` type($result)";
}

def Biquad_GaloisSqrt2Op : Biquad_Op<"galois_sqrt2", [Pure, SameOperandsAndResultType]> {
  let summary = "Involutive Galois automorphism sigma_sqrt2 : sqrt(2) -> -sqrt(2)";
  let arguments = (ins Biquad_RingType:$input);
  let results = (outs Biquad_RingType:$result);
  let assemblyFormat = "$input attr-dict `:` type($result)";
}

def Biquad_AdjGalOp : Biquad_Op<"adj_gal", [Pure]> {
  let summary = "Klein-4 Galois adjugate adjGal(x) for exact ZFractional4 inversion";
  let arguments = (ins Biquad_RingType:$input);
  let results = (outs Biquad_RingType:$adj, AnySignlessInteger:$normQ);
  let assemblyFormat = "$input attr-dict `:` type($input) `->` type($adj) `,` type($normQ)";
}

def Biquad_LinkABOp : Biquad_Op<"link_ab", [Pure, SameOperandsAndResultType]> {
  let summary = "Exact Sp(4, R) inter-torus linking L_{A -> B} with det(Omega_AB) = +phi^-3";
  let arguments = (ins Biquad_FiberType:$fiber);
  let results = (outs Biquad_FiberType:$linked);
  let assemblyFormat = "$fiber attr-dict `:` type($linked)";
}

def Biquad_UnlinkABOp : Biquad_Op<"unlink_ab", [Pure, SameOperandsAndResultType]> {
  let summary = "Exact symplectic inverse L_{A -> B}^-1 for bidirectional recall";
  let arguments = (ins Biquad_FiberType:$fiber);
  let results = (outs Biquad_FiberType:$unlinked);
  let assemblyFormat = "$fiber attr-dict `:` type($unlinked)";
}

def Biquad_MonopoleGateOp : Biquad_Op<"monopole_gate", [Pure]> {
  let summary = "Block C Disdyakis-42 monopole quarantine gate splitting Q (coherent) and P (E_shed)";
  let arguments = (ins Biquad_FiberType:$fiber, I8:$monopoleIdx, I8:$deltaTheta42);
  let results = (outs Biquad_FiberType:$qOut, I64:$eShedFlux);
  let assemblyFormat = "$fiber `,` $monopoleIdx `,` $deltaTheta42 attr-dict `:` type($fiber) `->` type($qOut) `,` type($eShedFlux)";
}

def Biquad_Stage5PackOp : Biquad_Op<"stage5_pack", [Pure]> {
  let summary = "Packs PSL(2,7) x PSL(2,13) x R/47R x Z/42Z + metadata into a 64-bit Stage5Word";
  let arguments = (ins I8:$psl7, I16:$psl13, Biquad_RingType:$state, I8:$torsion42, I16:$meta);
  let results = (outs I64:$word);
  let assemblyFormat = "operands attr-dict `:` functional-type(operands, results)";
}

#endif // BIQUAD_DIALECT_TD
