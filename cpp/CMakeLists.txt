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

add_library(civic_engine STATIC
  engine/src/core/AuthoritativeTransactionCheckpoint.cpp
  engine/src/core/Kernel.cpp
  engine/src/core/NativeEngine.cpp
  engine/src/core/RandomStreamRegistry.cpp
  engine/src/core/SnapshotRegistry.cpp
  engine/src/projection/CanonicalJson.cpp
  engine/src/world/WorldProjection.cpp
  engine/src/cadastre/CadastreProjection.cpp
  engine/src/buildings/BuildingsProjection.cpp
  engine/src/transportation/TransportationProjection.cpp
  engine/src/households/HouseholdsProjection.cpp
  engine/src/population/PopulationProjection.cpp
  engine/src/propertymarkets/PropertyMarketsProjection.cpp
  engine/src/realestate/RealEstateProjection.cpp
  engine/src/economy/EconomyProjection.cpp
  engine/src/services/ServicesProjection.cpp
  engine/src/utilities/UtilitiesProjection.cpp
  engine/src/persistence/SaveV9.cpp
  engine/src/bridge/civic_engine.cpp
)
target_include_directories(civic_engine PUBLIC engine/include)
target_link_libraries(civic_engine PUBLIC ${CIVIC_JSON_TARGET})
target_compile_definitions(civic_engine PUBLIC CIVIC_ENGINE_STATIC)
civic_enable_warnings(civic_engine)
civic_enable_sanitizers(civic_engine)

if(CIVIC_BUILD_TESTS)
  enable_testing()
  find_package(GTest CONFIG REQUIRED)
  add_executable(civic_engine_tests
    tests/core/CoreTests.cpp
    tests/core/K006KernelTests.cpp
    tests/core/LegacyCompatibilityTests.cpp
    tests/persistence/SaveV9Tests.cpp
    tests/parity/ParityTests.cpp
    tests/parity/LegacyCompatibilityParityTests.cpp
    tests/parity/WorldProjectionTests.cpp
    tests/parity/CadastreProjectionTests.cpp
    tests/parity/BuildingsProjectionTests.cpp
    tests/parity/TransportationProjectionTests.cpp
    tests/parity/HouseholdsProjectionTests.cpp
    tests/parity/PopulationProjectionTests.cpp
    tests/parity/PropertyMarketsProjectionTests.cpp
    tests/parity/RealEstateProjectionTests.cpp
    tests/parity/EconomyProjectionTests.cpp
    tests/parity/ServicesProjectionTests.cpp
    tests/parity/UtilitiesProjectionTests.cpp
  )
  target_compile_definitions(civic_engine_tests PRIVATE CIVIC_PRISM_FIXTURE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../tests/fixtures/prism-world")
  target_compile_definitions(civic_engine_tests PRIVATE CIVIC_PRISM_CADASTRE_FIXTURE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../tests/fixtures/prism-cadastre")
  target_compile_definitions(civic_engine_tests PRIVATE CIVIC_PRISM_BUILDINGS_FIXTURE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../tests/fixtures/prism-buildings")
  target_compile_definitions(civic_engine_tests PRIVATE CIVIC_PRISM_TRANSPORTATION_FIXTURE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../tests/fixtures/prism-transportation")
  target_compile_definitions(civic_engine_tests PRIVATE CIVIC_PRISM_HOUSEHOLDS_FIXTURE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../tests/fixtures/prism-households")
  target_compile_definitions(civic_engine_tests PRIVATE CIVIC_PRISM_POPULATION_FIXTURE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../tests/fixtures/prism-population")
  target_compile_definitions(civic_engine_tests PRIVATE CIVIC_PRISM_PROPERTYMARKETS_FIXTURE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../tests/fixtures/prism-propertymarkets")
  target_compile_definitions(civic_engine_tests PRIVATE CIVIC_PRISM_REALESTATE_FIXTURE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../tests/fixtures/prism-realestate")
  target_compile_definitions(civic_engine_tests PRIVATE CIVIC_PRISM_ECONOMY_FIXTURE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../tests/fixtures/prism-economy")
  target_compile_definitions(civic_engine_tests PRIVATE CIVIC_PRISM_SERVICES_FIXTURE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../tests/fixtures/prism-services")
  target_compile_definitions(civic_engine_tests PRIVATE CIVIC_PRISM_UTILITIES_FIXTURE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../tests/fixtures/prism-utilities")
  target_link_libraries(civic_engine_tests PRIVATE civic_engine GTest::gtest_main ${CIVIC_JSON_TARGET})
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
