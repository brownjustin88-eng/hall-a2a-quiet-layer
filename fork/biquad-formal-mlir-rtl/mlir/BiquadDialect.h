#ifndef BIQUAD_DIALECT_H
#define BIQUAD_DIALECT_H

#include "mlir/Bytecode/BytecodeOpInterface.h"
#include "mlir/IR/BuiltinTypes.h"
#include "mlir/IR/Dialect.h"
#include "mlir/IR/OpDefinition.h"
#include "mlir/Interfaces/InferTypeOpInterface.h"
#include "mlir/Interfaces/SideEffectInterfaces.h"
#include "mlir/Pass/Pass.h"

#include "BiquadDialect.h.inc"

#define GET_TYPEDEF_CLASSES
#include "BiquadTypes.h.inc"

#define GET_OP_CLASSES
#include "BiquadOps.h.inc"

namespace mlir::biquad {
void registerBiquadPasses();
} // namespace mlir::biquad

#endif // BIQUAD_DIALECT_H
