#include "BiquadDialect.h"

#include "mlir/Dialect/Arith/IR/Arith.h"
#include "mlir/Dialect/Func/IR/FuncOps.h"
#include "mlir/Dialect/Func/Transforms/FuncConversions.h"
#include "mlir/Dialect/Vector/IR/VectorOps.h"
#include "mlir/IR/BuiltinOps.h"
#include "mlir/IR/PatternMatch.h"
#include "mlir/Pass/Pass.h"
#include "mlir/Transforms/DialectConversion.h"
#include "mlir/Transforms/GreedyPatternRewriteDriver.h"
#include "llvm/Support/raw_ostream.h"

using namespace mlir;
using namespace mlir::biquad;

namespace {

// Include ALL 6 DRR algebraic rewrite patterns directly from BiquadRewrites.td!
#include "BiquadRewrites.inc"

//===----------------------------------------------------------------------===//
// Pass 1: --biquad-canonicalize (Runs all 6 algebraic cancellation rewrites)
//===----------------------------------------------------------------------===//
struct BiquadCanonicalizePass
    : public PassWrapper<BiquadCanonicalizePass, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(BiquadCanonicalizePass)
  StringRef getArgument() const final { return "biquad-canonicalize"; }
  StringRef getDescription() const final {
    return "Run all 6 BiquadRewrites.td algebraic cancellations (R_core, Galois, LinkAB)";
  }
  void runOnOperation() override {
    RewritePatternSet patterns(&getContext());
    populateWithGenerated(patterns);
    if (failed(applyPatternsAndFoldGreedily(getOperation(), std::move(patterns))))
      signalPassFailure();
  }
};

//===----------------------------------------------------------------------===//
// Helpers: Zero-Float 9-Mul Nested Karatsuba & 0-Mul Fibonacci Shift-Add
//===----------------------------------------------------------------------===//
static Value constInt(OpBuilder &b, Location loc, Type intTy, int64_t val) {
  return b.create<arith::ConstantOp>(loc, b.getIntegerAttr(intTy, val));
}

static Value shlConst(OpBuilder &b, Location loc, Value v, int64_t shift) {
  return b.create<arith::ShLIOp>(loc, v, constInt(b, loc, v.getType(), shift));
}

// Multiplier-free Fibonacci constant multiplication via pure shift-add:
//   13*x = (x << 3) + (x << 2) + x
//   21*x = (x << 4) + (x << 2) + x
//   34*x = (x << 5) + (x << 1)
static Value mul13ShiftAdd(OpBuilder &b, Location loc, Value x) {
  Value x8 = shlConst(b, loc, x, 3);
  Value x4 = shlConst(b, loc, x, 2);
  return b.create<arith::AddIOp>(loc, b.create<arith::AddIOp>(loc, x8, x4), x);
}

static Value mul21ShiftAdd(OpBuilder &b, Location loc, Value x) {
  Value x16 = shlConst(b, loc, x, 4);
  Value x4 = shlConst(b, loc, x, 2);
  return b.create<arith::AddIOp>(loc, b.create<arith::AddIOp>(loc, x16, x4), x);
}

static Value mul34ShiftAdd(OpBuilder &b, Location loc, Value x) {
  Value x32 = shlConst(b, loc, x, 5);
  Value x2 = shlConst(b, loc, x, 1);
  return b.create<arith::AddIOp>(loc, x32, x2);
}

// Exact 3-multiplication Karatsuba in Z[phi] (phi^2 = phi + 1):
//   p0 = u0 * v0, p1 = u1 * v1, p2 = (u0 + u1) * (v0 + v1)
//   out = (p0 + p1, p2 - p0)
static std::pair<Value, Value> zphiMulKaratsuba(OpBuilder &b, Location loc,
                                                Value u0, Value u1,
                                                Value v0, Value v1) {
  Value p0 = b.create<arith::MulIOp>(loc, u0, v0);
  Value p1 = b.create<arith::MulIOp>(loc, u1, v1);
  Value u01 = b.create<arith::AddIOp>(loc, u0, u1);
  Value v01 = b.create<arith::AddIOp>(loc, v0, v1);
  Value p2 = b.create<arith::MulIOp>(loc, u01, v01);
  Value r0 = b.create<arith::AddIOp>(loc, p0, p1);
  Value r1 = b.create<arith::SubIOp>(loc, p2, p0);
  return {r0, r1};
}

static Value extractLane(OpBuilder &b, Location loc, Value vec, int64_t idx) {
  return b.create<vector::ExtractOp>(loc, vec, ArrayRef<int64_t>{idx});
}

static Value packLanes(OpBuilder &b, Location loc, Type vecTy,
                       Value a, Value bb, Value c, Value d) {
  return b.create<vector::FromElementsOp>(loc, vecTy, ValueRange{a, bb, c, d});
}

//===----------------------------------------------------------------------===//
// Pass 2: --biquad-to-arith (Lowers !biquad.ring<W> -> vector<4xiW>, 0 floats!)
//===----------------------------------------------------------------------===//
struct BiquadTypeConverter : public TypeConverter {
  BiquadTypeConverter(MLIRContext *ctx) {
    addConversion([](Type t) { return t; });
    addConversion([ctx](RingType t) -> Type {
      return VectorType::get({4}, IntegerType::get(ctx, t.getBitWidth()));
    });
    addTargetMaterialization([](OpBuilder &b, Type resultType,
                                ValueRange inputs, Location loc) -> Value {
      return b.create<UnrealizedConversionCastOp>(loc, resultType, inputs).getResult(0);
    });
    addSourceMaterialization([](OpBuilder &b, Type resultType,
                                ValueRange inputs, Location loc) -> Value {
      return b.create<UnrealizedConversionCastOp>(loc, resultType, inputs).getResult(0);
    });
  }
};

struct LowerMakeOp : public OpConversionPattern<MakeOp> {
  using OpConversionPattern::OpConversionPattern;
  LogicalResult matchAndRewrite(MakeOp op, OpAdaptor adaptor,
                                ConversionPatternRewriter &rewriter) const override {
    Type resTy = getTypeConverter()->convertType(op.getType());
    rewriter.replaceOpWithNewOp<vector::FromElementsOp>(
        op, resTy, ValueRange{adaptor.getA(), adaptor.getB(), adaptor.getC(), adaptor.getD()});
    return success();
  }
};

struct LowerExtractOp : public OpConversionPattern<ExtractOp> {
  using OpConversionPattern::OpConversionPattern;
  LogicalResult matchAndRewrite(ExtractOp op, OpAdaptor adaptor,
                                ConversionPatternRewriter &rewriter) const override {
    Location loc = op.getLoc();
    Value v = adaptor.getInput();
    Value a = extractLane(rewriter, loc, v, 0);
    Value b = extractLane(rewriter, loc, v, 1);
    Value c = extractLane(rewriter, loc, v, 2);
    Value d = extractLane(rewriter, loc, v, 3);
    rewriter.replaceOp(op, ValueRange{a, b, c, d});
    return success();
  }
};

struct LowerAddOp : public OpConversionPattern<AddOp> {
  using OpConversionPattern::OpConversionPattern;
  LogicalResult matchAndRewrite(AddOp op, OpAdaptor adaptor,
                                ConversionPatternRewriter &rewriter) const override {
    rewriter.replaceOpWithNewOp<arith::AddIOp>(op, adaptor.getLhs(), adaptor.getRhs());
    return success();
  }
};

struct LowerSubOp : public OpConversionPattern<SubOp> {
  using OpConversionPattern::OpConversionPattern;
  LogicalResult matchAndRewrite(SubOp op, OpAdaptor adaptor,
                                ConversionPatternRewriter &rewriter) const override {
    rewriter.replaceOpWithNewOp<arith::SubIOp>(op, adaptor.getLhs(), adaptor.getRhs());
    return success();
  }
};

struct LowerMulOp : public OpConversionPattern<MulOp> {
  using OpConversionPattern::OpConversionPattern;
  LogicalResult matchAndRewrite(MulOp op, OpAdaptor adaptor,
                                ConversionPatternRewriter &rewriter) const override {
    Location loc = op.getLoc();
    Type resTy = getTypeConverter()->convertType(op.getType());
    Value x = adaptor.getLhs();
    Value y = adaptor.getRhs();
    Value xa = extractLane(rewriter, loc, x, 0);
    Value xb = extractLane(rewriter, loc, x, 1);
    Value xc = extractLane(rewriter, loc, x, 2);
    Value xd = extractLane(rewriter, loc, x, 3);
    Value ya = extractLane(rewriter, loc, y, 0);
    Value yb = extractLane(rewriter, loc, y, 1);
    Value yc = extractLane(rewriter, loc, y, 2);
    Value yd = extractLane(rewriter, loc, y, 3);

    // Exact 9-multiplication nested Karatsuba over Z[phi, sqrt(2)] (ZERO floats!)
    auto [m1_0, m1_1] = zphiMulKaratsuba(rewriter, loc, xa, xb, ya, yb);
    auto [m2_0, m2_1] = zphiMulKaratsuba(rewriter, loc, xc, xd, yc, yd);
    Value xac = rewriter.create<arith::AddIOp>(loc, xa, xc);
    Value xbd = rewriter.create<arith::AddIOp>(loc, xb, xd);
    Value yac = rewriter.create<arith::AddIOp>(loc, ya, yc);
    Value ybd = rewriter.create<arith::AddIOp>(loc, yb, yd);
    auto [m3_0, m3_1] = zphiMulKaratsuba(rewriter, loc, xac, xbd, yac, ybd);

    Value za = rewriter.create<arith::AddIOp>(loc, m1_0, shlConst(rewriter, loc, m2_0, 1));
    Value zb = rewriter.create<arith::AddIOp>(loc, m1_1, shlConst(rewriter, loc, m2_1, 1));
    Value zc = rewriter.create<arith::SubIOp>(
        loc, rewriter.create<arith::SubIOp>(loc, m3_0, m1_0), m2_0);
    Value zd = rewriter.create<arith::SubIOp>(
        loc, rewriter.create<arith::SubIOp>(loc, m3_1, m1_1), m2_1);

    rewriter.replaceOp(op, packLanes(rewriter, loc, resTy, za, zb, zc, zd));
    return success();
  }
};

struct LowerRCoreScaleOp : public OpConversionPattern<RCoreScaleOp> {
  using OpConversionPattern::OpConversionPattern;
  LogicalResult matchAndRewrite(RCoreScaleOp op, OpAdaptor adaptor,
                                ConversionPatternRewriter &rewriter) const override {
    Location loc = op.getLoc();
    Type resTy = getTypeConverter()->convertType(op.getType());
    Value x = adaptor.getInput();
    Value xa = extractLane(rewriter, loc, x, 0);
    Value xb = extractLane(rewriter, loc, x, 1);
    Value xc = extractLane(rewriter, loc, x, 2);
    Value xd = extractLane(rewriter, loc, x, 3);

    // Exact 0-DSP Fibonacci shift-add: R_core = 13 + 21*phi
    Value za = rewriter.create<arith::AddIOp>(loc, mul13ShiftAdd(rewriter, loc, xa),
                                                   mul21ShiftAdd(rewriter, loc, xb));
    Value zb = rewriter.create<arith::AddIOp>(loc, mul21ShiftAdd(rewriter, loc, xa),
                                                   mul34ShiftAdd(rewriter, loc, xb));
    Value zc = rewriter.create<arith::AddIOp>(loc, mul13ShiftAdd(rewriter, loc, xc),
                                                   mul21ShiftAdd(rewriter, loc, xd));
    Value zd = rewriter.create<arith::AddIOp>(loc, mul21ShiftAdd(rewriter, loc, xc),
                                                   mul34ShiftAdd(rewriter, loc, xd));
    rewriter.replaceOp(op, packLanes(rewriter, loc, resTy, za, zb, zc, zd));
    return success();
  }
};

struct LowerRCoreInvOp : public OpConversionPattern<RCoreInvOp> {
  using OpConversionPattern::OpConversionPattern;
  LogicalResult matchAndRewrite(RCoreInvOp op, OpAdaptor adaptor,
                                ConversionPatternRewriter &rewriter) const override {
    Location loc = op.getLoc();
    Type resTy = getTypeConverter()->convertType(op.getType());
    Value x = adaptor.getInput();
    Value xa = extractLane(rewriter, loc, x, 0);
    Value xb = extractLane(rewriter, loc, x, 1);
    Value xc = extractLane(rewriter, loc, x, 2);
    Value xd = extractLane(rewriter, loc, x, 3);

    // Exact 0-DSP Fibonacci shift-add: R_core^-1 = 34 - 21*phi
    Value za = rewriter.create<arith::SubIOp>(loc, mul34ShiftAdd(rewriter, loc, xa),
                                                   mul21ShiftAdd(rewriter, loc, xb));
    Value zb = rewriter.create<arith::SubIOp>(loc, mul13ShiftAdd(rewriter, loc, xb),
                                                   mul21ShiftAdd(rewriter, loc, xa));
    Value zc = rewriter.create<arith::SubIOp>(loc, mul34ShiftAdd(rewriter, loc, xc),
                                                   mul21ShiftAdd(rewriter, loc, xd));
    Value zd = rewriter.create<arith::SubIOp>(loc, mul13ShiftAdd(rewriter, loc, xd),
                                                   mul21ShiftAdd(rewriter, loc, xc));
    rewriter.replaceOp(op, packLanes(rewriter, loc, resTy, za, zb, zc, zd));
    return success();
  }
};

struct LowerGaloisPhiOp : public OpConversionPattern<GaloisPhiOp> {
  using OpConversionPattern::OpConversionPattern;
  LogicalResult matchAndRewrite(GaloisPhiOp op, OpAdaptor adaptor,
                                ConversionPatternRewriter &rewriter) const override {
    Location loc = op.getLoc();
    Type resTy = getTypeConverter()->convertType(op.getType());
    Value x = adaptor.getInput();
    Value xa = extractLane(rewriter, loc, x, 0);
    Value xb = extractLane(rewriter, loc, x, 1);
    Value xc = extractLane(rewriter, loc, x, 2);
    Value xd = extractLane(rewriter, loc, x, 3);
    Value z0 = constInt(rewriter, loc, xa.getType(), 0);
    Value za = rewriter.create<arith::AddIOp>(loc, xa, xb);
    Value zb = rewriter.create<arith::SubIOp>(loc, z0, xb);
    Value zc = rewriter.create<arith::AddIOp>(loc, xc, xd);
    Value zd = rewriter.create<arith::SubIOp>(loc, z0, xd);
    rewriter.replaceOp(op, packLanes(rewriter, loc, resTy, za, zb, zc, zd));
    return success();
  }
};

struct LowerGaloisSqrt2Op : public OpConversionPattern<GaloisSqrt2Op> {
  using OpConversionPattern::OpConversionPattern;
  LogicalResult matchAndRewrite(GaloisSqrt2Op op, OpAdaptor adaptor,
                                ConversionPatternRewriter &rewriter) const override {
    Location loc = op.getLoc();
    Type resTy = getTypeConverter()->convertType(op.getType());
    Value x = adaptor.getInput();
    Value xa = extractLane(rewriter, loc, x, 0);
    Value xb = extractLane(rewriter, loc, x, 1);
    Value xc = extractLane(rewriter, loc, x, 2);
    Value xd = extractLane(rewriter, loc, x, 3);
    Value z0 = constInt(rewriter, loc, xa.getType(), 0);
    Value zc = rewriter.create<arith::SubIOp>(loc, z0, xc);
    Value zd = rewriter.create<arith::SubIOp>(loc, z0, xd);
    rewriter.replaceOp(op, packLanes(rewriter, loc, resTy, xa, xb, zc, zd));
    return success();
  }
};

struct BiquadToArithPass
    : public PassWrapper<BiquadToArithPass, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(BiquadToArithPass)
  StringRef getArgument() const final { return "biquad-to-arith"; }
  StringRef getDescription() const final {
    return "Lower biquad dialect to 9-mul Karatsuba + 0-mul Fibonacci shift-add arith/vector IR";
  }
  void getDependentDialects(DialectRegistry &registry) const override {
    registry.insert<arith::ArithDialect, vector::VectorDialect, func::FuncDialect>();
  }
  void runOnOperation() override {
    MLIRContext *ctx = &getContext();
    BiquadTypeConverter tc(ctx);
    ConversionTarget target(*ctx);
    target.addLegalDialect<arith::ArithDialect, vector::VectorDialect>();
    target.addIllegalDialect<BiquadDialect>();
    target.addDynamicallyLegalOp<func::FuncOp>([&](func::FuncOp op) {
      return tc.isSignatureLegal(op.getFunctionType()) &&
             tc.isLegal(&op.getBody());
    });
    target.addDynamicallyLegalOp<func::ReturnOp>(
        [&](func::ReturnOp op) { return tc.isLegal(op); });
    target.addDynamicallyLegalOp<func::CallOp>(
        [&](func::CallOp op) { return tc.isLegal(op); });

    RewritePatternSet patterns(ctx);
    patterns.add<LowerMakeOp, LowerExtractOp, LowerAddOp, LowerSubOp,
                 LowerMulOp, LowerRCoreScaleOp, LowerRCoreInvOp,
                 LowerGaloisPhiOp, LowerGaloisSqrt2Op>(tc, ctx);
    populateFunctionOpInterfaceTypeConversionPattern<func::FuncOp>(patterns, tc);
    populateReturnOpTypeConversionPattern(patterns, tc);
    populateCallOpTypeConversionPattern(patterns, tc);

    if (failed(applyPartialConversion(getOperation(), target, std::move(patterns))))
      signalPassFailure();
  }
};

//===----------------------------------------------------------------------===//
// Pass 3: --biquad-emit-circt-hw (Emits CIRCT hw+comb MLIR ready for circt-opt --export-verilog!)
//===----------------------------------------------------------------------===//
struct BiquadEmitCirctHwPass
    : public PassWrapper<BiquadEmitCirctHwPass, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(BiquadEmitCirctHwPass)
  StringRef getArgument() const final { return "biquad-emit-circt-hw"; }
  StringRef getDescription() const final {
    return "Emit CIRCT hw/comb MLIR for biquad.mul (9-mul Karatsuba) + biquad.r_core_scale (0-DSP) for circt-opt --export-verilog";
  }

  void runOnOperation() override {
    ModuleOp mod = getOperation();
    bool hasMul = false;
    bool hasRCore = false;
    unsigned laneW = 32;
    mod.walk([&](Operation *op) {
      if (auto m = dyn_cast<MulOp>(op)) {
        hasMul = true;
        laneW = m.getLhs().getType().getBitWidth();
      }
      if (auto rc = dyn_cast<RCoreScaleOp>(op)) {
        hasRCore = true;
        laneW = rc.getInput().getType().getBitWidth();
      }
    });

    // Emit pure, exact-width CIRCT hw + comb dialect IR directly to stdout (consumed by circt-opt --export-verilog!)
    unsigned owMul = 2 * laneW + 5; // 69 bits for W=32 (matches biquad_karatsuba_alu.sv bit-for-bit!)
    unsigned owUni = laneW + 7;     // 39 bits for W=32 (matches phi8_galois_unit.sv bit-for-bit!)
    unsigned wP1 = laneW + 1;
    unsigned wP2 = laneW + 2;
    auto &os = llvm::outs();
    os << "// Auto-lowered from MLIR biquad dialect by biquad-opt --biquad-emit-circt-hw\n";
    os << "module {\n";
    if (hasMul) {
      os << "  hw.module @biquad_mlir_karatsuba_comb(\n"
         << "      in %xa : i" << laneW << ", in %xb : i" << laneW
         << ", in %xc : i" << laneW << ", in %xd : i" << laneW << ",\n"
         << "      in %ya : i" << laneW << ", in %yb : i" << laneW
         << ", in %yc : i" << laneW << ", in %yd : i" << laneW << ",\n"
         << "      out za : i" << owMul << ", out zb : i" << owMul
         << ", out zc : i" << owMul << ", out zd : i" << owMul << ") {\n";
      auto emitSext = [&](StringRef dst, StringRef src, unsigned sw, unsigned dw) {
        unsigned diff = dw - sw;
        os << "    %" << dst << "_sign = comb.extract %" << src << " from " << (sw - 1) << " : (i" << sw << ") -> i1\n";
        os << "    %" << dst << "_rep = comb.replicate %" << dst << "_sign : (i1) -> i" << diff << "\n";
        os << "    %" << dst << " = comb.concat %" << dst << "_rep, %" << src << " : i" << diff << ", i" << sw << "\n";
      };
      for (const char *nm : {"xa", "xb", "xc", "xd", "ya", "yb", "yc", "yd"}) {
        emitSext(std::string(nm) + "_e", nm, laneW, owMul);
      }
      auto emitZphi = [&](StringRef pfx, StringRef u0, StringRef u1, StringRef v0, StringRef v1) {
        os << "    %" << pfx << "_p0 = comb.mul %" << u0 << ", %" << v0 << " : i" << owMul << "\n";
        os << "    %" << pfx << "_p1 = comb.mul %" << u1 << ", %" << v1 << " : i" << owMul << "\n";
        os << "    %" << pfx << "_us = comb.add %" << u0 << ", %" << u1 << " : i" << owMul << "\n";
        os << "    %" << pfx << "_vs = comb.add %" << v0 << ", %" << v1 << " : i" << owMul << "\n";
        os << "    %" << pfx << "_p2 = comb.mul %" << pfx << "_us, %" << pfx << "_vs : i" << owMul << "\n";
        os << "    %" << pfx << "_r0 = comb.add %" << pfx << "_p0, %" << pfx << "_p1 : i" << owMul << "\n";
        os << "    %" << pfx << "_r1 = comb.sub %" << pfx << "_p2, %" << pfx << "_p0 : i" << owMul << "\n";
      };
      // Exactly 9 hardware multipliers: m1 (3) + m2 (3) + m3 (3) = 9 comb.mul!
      emitZphi("m1", "xa_e", "xb_e", "ya_e", "yb_e");
      emitZphi("m2", "xc_e", "xd_e", "yc_e", "yd_e");
      os << "    %xac = comb.add %xa_e, %xc_e : i" << owMul << "\n";
      os << "    %xbd = comb.add %xb_e, %xd_e : i" << owMul << "\n";
      os << "    %yac = comb.add %ya_e, %yc_e : i" << owMul << "\n";
      os << "    %ybd = comb.add %yb_e, %yd_e : i" << owMul << "\n";
      emitZphi("m3", "xac", "xbd", "yac", "ybd");
      os << "    %c1 = hw.constant 1 : i" << owMul << "\n";
      os << "    %m2_r0_x2 = comb.shl %m2_r0, %c1 : i" << owMul << "\n";
      os << "    %m2_r1_x2 = comb.shl %m2_r1, %c1 : i" << owMul << "\n";
      os << "    %za = comb.add %m1_r0, %m2_r0_x2 : i" << owMul << "\n";
      os << "    %zb = comb.add %m1_r1, %m2_r1_x2 : i" << owMul << "\n";
      os << "    %zc0 = comb.sub %m3_r0, %m1_r0 : i" << owMul << "\n";
      os << "    %zc = comb.sub %zc0, %m2_r0 : i" << owMul << "\n";
      os << "    %zd0 = comb.sub %m3_r1, %m1_r1 : i" << owMul << "\n";
      os << "    %zd = comb.sub %zd0, %m2_r1 : i" << owMul << "\n";
      os << "    hw.output %za, %zb, %zc, %zd : i" << owMul << ", i" << owMul
         << ", i" << owMul << ", i" << owMul << "\n";
      os << "  }\n";
    }
    if (hasRCore) {
      os << "  hw.module @biquad_mlir_rcore_comb(\n"
         << "      in %xa : i" << laneW << ", in %xb : i" << laneW
         << ", in %xc : i" << laneW << ", in %xd : i" << laneW << ",\n"
         << "      out ya : i" << owUni << ", out yb : i" << owUni
         << ", out yc : i" << owUni << ", out yd : i" << owUni << ") {\n";
      auto emitSext = [&](StringRef dst, StringRef src, unsigned sw, unsigned dw) {
        unsigned diff = dw - sw;
        os << "    %" << dst << "_sign = comb.extract %" << src << " from " << (sw - 1) << " : (i" << sw << ") -> i1\n";
        os << "    %" << dst << "_rep = comb.replicate %" << dst << "_sign : (i1) -> i" << diff << "\n";
        os << "    %" << dst << " = comb.concat %" << dst << "_rep, %" << src << " : i" << diff << ", i" << sw << "\n";
      };
      for (const char *nm : {"xa", "xb", "xc", "xd"}) {
        emitSext(std::string(nm) + "_e", nm, laneW, owUni);
      }
      os << "    %s1 = hw.constant 1 : i" << owUni << "\n";
      os << "    %s2 = hw.constant 2 : i" << owUni << "\n";
      os << "    %s3 = hw.constant 3 : i" << owUni << "\n";
      os << "    %s4 = hw.constant 4 : i" << owUni << "\n";
      os << "    %s5 = hw.constant 5 : i" << owUni << "\n";
      auto emitF13 = [&](StringRef out, StringRef x) {
        os << "    %" << out << "_8 = comb.shl %" << x << ", %s3 : i" << owUni << "\n";
        os << "    %" << out << "_4 = comb.shl %" << x << ", %s2 : i" << owUni << "\n";
        os << "    %" << out << "_12 = comb.add %" << out << "_8, %" << out << "_4 : i" << owUni << "\n";
        os << "    %" << out << " = comb.add %" << out << "_12, %" << x << " : i" << owUni << "\n";
      };
      auto emitF21 = [&](StringRef out, StringRef x) {
        os << "    %" << out << "_16 = comb.shl %" << x << ", %s4 : i" << owUni << "\n";
        os << "    %" << out << "_4 = comb.shl %" << x << ", %s2 : i" << owUni << "\n";
        os << "    %" << out << "_20 = comb.add %" << out << "_16, %" << out << "_4 : i" << owUni << "\n";
        os << "    %" << out << " = comb.add %" << out << "_20, %" << x << " : i" << owUni << "\n";
      };
      auto emitF34 = [&](StringRef out, StringRef x) {
        os << "    %" << out << "_32 = comb.shl %" << x << ", %s5 : i" << owUni << "\n";
        os << "    %" << out << "_2 = comb.shl %" << x << ", %s1 : i" << owUni << "\n";
        os << "    %" << out << " = comb.add %" << out << "_32, %" << out << "_2 : i" << owUni << "\n";
      };
      emitF13("xa13", "xa_e"); emitF21("xb21", "xb_e");
      emitF21("xa21", "xa_e"); emitF34("xb34", "xb_e");
      emitF13("xc13", "xc_e"); emitF21("xd21", "xd_e");
      emitF21("xc21", "xc_e"); emitF34("xd34", "xd_e");
      os << "    %ya = comb.add %xa13, %xb21 : i" << owUni << "\n";
      os << "    %yb = comb.add %xa21, %xb34 : i" << owUni << "\n";
      os << "    %yc = comb.add %xc13, %xd21 : i" << owUni << "\n";
      os << "    %yd = comb.add %xc21, %xd34 : i" << owUni << "\n";
      os << "    hw.output %ya, %yb, %yc, %yd : i" << owUni << ", i" << owUni
         << ", i" << owUni << ", i" << owUni << "\n";
      os << "  }\n";
    }
    os << "}\n";
    (void)wP1; (void)wP2;
  }
};

} // namespace

void mlir::biquad::registerBiquadPasses() {
  PassRegistration<BiquadCanonicalizePass>();
  PassRegistration<BiquadToArithPass>();
  PassRegistration<BiquadEmitCirctHwPass>();
}
