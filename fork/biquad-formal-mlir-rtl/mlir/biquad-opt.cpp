#include "BiquadDialect.h"

#include "mlir/Dialect/Arith/IR/Arith.h"
#include "mlir/Dialect/ControlFlow/IR/ControlFlow.h"
#include "mlir/Dialect/Func/IR/FuncOps.h"
#include "mlir/Dialect/LLVMIR/LLVMDialect.h"
#include "mlir/Dialect/MemRef/IR/MemRef.h"
#include "mlir/Dialect/SCF/IR/SCF.h"
#include "mlir/Dialect/Vector/IR/VectorOps.h"
#include "mlir/IR/DialectRegistry.h"
#include "mlir/Transforms/Passes.h"
#include "mlir/Tools/mlir-opt/MlirOptMain.h"

int main(int argc, char **argv) {
  mlir::DialectRegistry registry;
  registry.insert<
      mlir::biquad::BiquadDialect,
      mlir::arith::ArithDialect,
      mlir::cf::ControlFlowDialect,
      mlir::func::FuncDialect,
      mlir::LLVM::LLVMDialect,
      mlir::memref::MemRefDialect,
      mlir::scf::SCFDialect,
      mlir::vector::VectorDialect>();

  mlir::registerCanonicalizerPass();
  mlir::registerCSEPass();
  mlir::biquad::registerBiquadPasses();

  return mlir::asMainReturnCode(
      mlir::MlirOptMain(argc, argv, "Sovereign Shtuka Zero-Float Biquad MLIR Compiler\n", registry));
}
