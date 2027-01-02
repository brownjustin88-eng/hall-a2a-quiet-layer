cmake_minimum_required(VERSION 3.20)
project(biquad-mlir LANGUAGES CXX C)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

find_package(LLVM REQUIRED CONFIG)
find_package(MLIR REQUIRED CONFIG)

message(STATUS "Using MLIRConfig.cmake in: ${MLIR_DIR}")
message(STATUS "Using LLVMConfig.cmake in: ${LLVM_DIR}")

list(APPEND CMAKE_MODULE_PATH "${MLIR_CMAKE_DIR}")
list(APPEND CMAKE_MODULE_PATH "${LLVM_CMAKE_DIR}")
include(TableGen)
include(AddLLVM)
include(AddMLIR)
include(HandleLLVMOptions)

include_directories(${LLVM_INCLUDE_DIRS})
include_directories(${MLIR_INCLUDE_DIRS})
include_directories(${CMAKE_CURRENT_SOURCE_DIR})
include_directories(${CMAKE_CURRENT_BINARY_DIR})

set(MLIR_TBLGEN_EXE "/usr/bin/mlir-tblgen-19" CACHE FILEPATH "mlir-tblgen-19 executable")
set(MLIR_TD_INCLUDES
  "-I${CMAKE_CURRENT_SOURCE_DIR}"
  "-I/usr/lib/llvm-19/include"
  "-I${MLIR_INCLUDE_DIRS}"
)

function(biquad_tblgen output flag input)
  add_custom_command(
    OUTPUT "${CMAKE_CURRENT_BINARY_DIR}/${output}"
    COMMAND "${MLIR_TBLGEN_EXE}" ${flag} ${MLIR_TD_INCLUDES}
            "${CMAKE_CURRENT_SOURCE_DIR}/${input}"
            -o "${CMAKE_CURRENT_BINARY_DIR}/${output}"
    DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/${input}"
            "${CMAKE_CURRENT_SOURCE_DIR}/BiquadDialect.td"
    COMMENT "Generating ${output} via mlir-tblgen-19"
  )
endfunction()

biquad_tblgen(BiquadDialect.h.inc     --gen-dialect-decls BiquadDialect.td)
biquad_tblgen(BiquadDialect.cpp.inc   --gen-dialect-defs  BiquadDialect.td)
biquad_tblgen(BiquadTypes.h.inc       --gen-typedef-decls BiquadDialect.td)
biquad_tblgen(BiquadTypes.cpp.inc     --gen-typedef-defs  BiquadDialect.td)
biquad_tblgen(BiquadOps.h.inc         --gen-op-decls      BiquadDialect.td)
biquad_tblgen(BiquadOps.cpp.inc       --gen-op-defs       BiquadDialect.td)
biquad_tblgen(BiquadRewrites.inc      --gen-rewriters     BiquadRewrites.td)

add_custom_target(BiquadTableGen ALL
  DEPENDS
    "${CMAKE_CURRENT_BINARY_DIR}/BiquadDialect.h.inc"
    "${CMAKE_CURRENT_BINARY_DIR}/BiquadDialect.cpp.inc"
    "${CMAKE_CURRENT_BINARY_DIR}/BiquadTypes.h.inc"
    "${CMAKE_CURRENT_BINARY_DIR}/BiquadTypes.cpp.inc"
    "${CMAKE_CURRENT_BINARY_DIR}/BiquadOps.h.inc"
    "${CMAKE_CURRENT_BINARY_DIR}/BiquadOps.cpp.inc"
    "${CMAKE_CURRENT_BINARY_DIR}/BiquadRewrites.inc"
)

add_executable(biquad-opt
  BiquadDialect.cpp
  BiquadLowering.cpp
  biquad-opt.cpp
)
add_dependencies(biquad-opt BiquadTableGen)

target_link_libraries(biquad-opt PRIVATE
  MLIRIR
  MLIRSupport
  MLIRParser
  MLIRPass
  MLIRTransforms
  MLIRTransformUtils
  MLIRRewrite
  MLIROptLib
  MLIRFuncDialect
  MLIRFuncTransforms
  MLIRArithDialect
  MLIRVectorDialect
  MLIRSCFDialect
  MLIRMemRefDialect
  MLIRControlFlowDialect
  MLIRLLVMDialect
  LLVM
)
