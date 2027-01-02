#include "BiquadDialect.h"
#include "mlir/IR/Builders.h"
#include "mlir/IR/DialectImplementation.h"
#include "llvm/ADT/TypeSwitch.h"

using namespace mlir;
using namespace mlir::biquad;

#include "BiquadDialect.cpp.inc"

#define GET_TYPEDEF_CLASSES
#include "BiquadTypes.cpp.inc"

#define GET_OP_CLASSES
#include "BiquadOps.cpp.inc"

void BiquadDialect::initialize() {
  addTypes<
#define GET_TYPEDEF_LIST
#include "BiquadTypes.cpp.inc"
      >();
  addOperations<
#define GET_OP_LIST
#include "BiquadOps.cpp.inc"
      >();
}
