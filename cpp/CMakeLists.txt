cmake_minimum_required(VERSION 3.30)
project(civic_foundry_native LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

include(cmake/CivicOptions.cmake)
include(cmake/CivicWarnings.cmake)
include(cmake/CivicSanitizers.cmake)

find_package(json-c CONFIG QUIET)
if(TARGET json-c::json-c)
  set(CIVIC_JSON_TARGET json-c::json-c)
else()
  find_package(PkgConfig REQUIRED)
  pkg_check_modules(JSONC REQUIRED IMPORTED_TARGET json-c)
  set(CIVIC_JSON_TARGET PkgConfig::JSONC)
endif()

# Vendored V8 12.4 fdlibm: the exact Math.* implementation of the TypeScript
# reference runtime (Node.js 22). Third-party code, so project warnings are off.
add_library(civic_v8_fdlibm OBJECT third_party/v8-fdlibm/ieee754.cc)
target_include_directories(civic_v8_fdlibm PUBLIC third_party/v8-fdlibm)
civic_enable_deterministic_fp(civic_v8_fdlibm)
civic_enable_sanitizers(civic_v8_fdlibm)

add_library(civic_engine STATIC
  engine/src/core/AuthoritativeTransactionCheckpoint.cpp
  engine/src/core/CoreTypes.cpp
  engine/src/core/Kernel.cpp
  engine/src/core/NativeEngine.cpp
  engine/src/core/RandomStreamRegistry.cpp
  engine/src/core/SeededRandom.cpp
  engine/src/jsmath/JsMath.cpp
  engine/src/jsmath/JsString.cpp
  engine/src/world/generation/WorldGenerationConfig.cpp
  engine/src/world/geometry/GeometryIndex.cpp
  engine/src/world/geometry/PolygonMath.cpp
  engine/src/world/geometry/SegmentMath.cpp
  engine/src/world/geography/AdministrativeBoundaryGenerator.cpp
  engine/src/world/geography/GeographyHierarchy.cpp
  engine/src/world/hydrology/DepressionResolver.cpp
  engine/src/world/hydrology/DrainageGraph.cpp
  engine/src/world/hydrology/FloodModel.cpp
  engine/src/world/hydrology/HydrologyModel.cpp
  engine/src/world/hydrology/WatershedModel.cpp
  engine/src/world/terrain/LegacyTerrainAdapter.cpp
  engine/src/world/terrain/SoilModel.cpp
  engine/src/world/terrain/TerrainField.cpp
  engine/src/world/terrain/TerrainGenerator.cpp
  engine/src/world/terrain/TerrainGrid.cpp
  $<TARGET_OBJECTS:civic_v8_fdlibm>
  engine/src/core/SnapshotRegistry.cpp
  engine/src/persistence/SaveV9.cpp
  engine/src/bridge/civic_engine.cpp
)
target_include_directories(civic_engine PUBLIC engine/include PRIVATE third_party/v8-fdlibm)
target_link_libraries(civic_engine PUBLIC ${CIVIC_JSON_TARGET})
target_compile_definitions(civic_engine PUBLIC CIVIC_ENGINE_STATIC)
civic_enable_warnings(civic_engine)
civic_enable_deterministic_fp(civic_engine)
civic_enable_sanitizers(civic_engine)

if(CIVIC_BUILD_TESTS)
  enable_testing()
  find_package(GTest CONFIG REQUIRED)
  add_executable(civic_engine_tests
    tests/core/CoreTests.cpp
    tests/core/K006KernelTests.cpp
    tests/core/K012ClockAndTypesTests.cpp
    tests/core/SeededRandomTests.cpp
    tests/jsmath/JsMathParityTests.cpp
    tests/world/W001GeometryParityTests.cpp
    tests/world/W002TerrainParityTests.cpp
    tests/world/W003HydrologyParityTests.cpp
    tests/world/W004GeographyParityTests.cpp
    tests/core/LegacyCompatibilityTests.cpp
    tests/persistence/SaveV9Tests.cpp
    tests/parity/ParityTests.cpp
    tests/parity/LegacyCompatibilityParityTests.cpp
  )
  target_link_libraries(civic_engine_tests PRIVATE civic_engine GTest::gtest_main ${CIVIC_JSON_TARGET})
  target_compile_definitions(civic_engine_tests PRIVATE CIVIC_PARITY_FIXTURE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/tests/fixtures/parity")
  civic_enable_deterministic_fp(civic_engine_tests)
  civic_enable_warnings(civic_engine_tests)
  civic_enable_sanitizers(civic_engine_tests)
  add_executable(civic_c_abi_smoke tests/parity/c_abi_smoke.c)
  target_link_libraries(civic_c_abi_smoke PRIVATE civic_engine)
  civic_enable_sanitizers(civic_c_abi_smoke)
  add_test(NAME civic_c_abi_smoke COMMAND civic_c_abi_smoke)
  set_tests_properties(civic_c_abi_smoke PROPERTIES LABELS "native;smoke;abi")
  include(GoogleTest)
  gtest_discover_tests(
    civic_engine_tests
    PROPERTIES LABELS "native;engine"
  )
endif()

if(CIVIC_BUILD_NAPI)
  find_program(NODE_EXECUTABLE node REQUIRED)
  set(CIVIC_NODE_INCLUDE_DIR "" CACHE PATH "Explicit Node-API header directory")
  set(CIVIC_NODE_LIBRARY "" CACHE FILEPATH "Explicit node.lib path for Windows")
  if(CIVIC_NODE_INCLUDE_DIR)
    set(NODE_INCLUDE_DIR "${CIVIC_NODE_INCLUDE_DIR}")
  else()
    execute_process(
      COMMAND ${NODE_EXECUTABLE} -p "const p=require('path'); const root=process.platform==='win32'?p.dirname(process.execPath):p.resolve(p.dirname(process.execPath),'..'); p.join(root,'include','node')"
      OUTPUT_VARIABLE NODE_INCLUDE_DIR
      OUTPUT_STRIP_TRAILING_WHITESPACE
    )
  endif()
  if(NOT EXISTS "${NODE_INCLUDE_DIR}/node_api.h")
    message(FATAL_ERROR "node_api.h not found at ${NODE_INCLUDE_DIR}")
  endif()
  add_library(civic_native MODULE bindings/napi/civic_native.cpp)
  target_include_directories(civic_native PRIVATE engine/include "${NODE_INCLUDE_DIR}")
  target_link_libraries(civic_native PRIVATE civic_engine)
  if(WIN32)
    if(CIVIC_NODE_LIBRARY)
      set(NODE_LIBRARY "${CIVIC_NODE_LIBRARY}")
    else()
      execute_process(
        COMMAND ${NODE_EXECUTABLE} -p "require('path').join(require('path').dirname(process.execPath),'node.lib')"
        OUTPUT_VARIABLE NODE_LIBRARY
        OUTPUT_STRIP_TRAILING_WHITESPACE
      )
    endif()
    if(NOT EXISTS "${NODE_LIBRARY}")
      message(FATAL_ERROR "node.lib not found at ${NODE_LIBRARY}")
    endif()
    target_link_libraries(civic_native PRIVATE "${NODE_LIBRARY}")
  endif()
  set_target_properties(civic_native PROPERTIES PREFIX "" SUFFIX ".node")
  civic_enable_warnings(civic_native)
  civic_enable_sanitizers(civic_native)
  if(CIVIC_BUILD_TESTS)
    add_test(NAME civic_napi_smoke COMMAND ${NODE_EXECUTABLE} ${CMAKE_CURRENT_SOURCE_DIR}/bindings/napi/test.mjs $<TARGET_FILE:civic_native>)
    set_tests_properties(civic_napi_smoke PROPERTIES LABELS "native;smoke;napi")
  endif()
endif()

if(CIVIC_BUILD_WASM)
  if(NOT EMSCRIPTEN)
    message(FATAL_ERROR "CIVIC_BUILD_WASM requires the Emscripten toolchain")
  endif()
  add_executable(civic_wasm bindings/wasm/civic_wasm.cpp)
  target_link_libraries(civic_wasm PRIVATE civic_engine)
  set_target_properties(civic_wasm PROPERTIES SUFFIX ".js")
endif()
