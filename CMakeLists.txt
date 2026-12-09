cmake_minimum_required(VERSION 3.20)
project(cpprustser VERSION 0.1.0 LANGUAGES C CXX)

if(NOT WIN32 OR NOT MSVC)
    message(FATAL_ERROR "This project requires Windows and the MSVC toolchain.")
endif()

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CONFIGURATION_TYPES Debug Release CACHE STRING "" FORCE)

if(CMAKE_SIZEOF_VOID_P EQUAL 8)
    set(RUST_TARGET x86_64-pc-windows-msvc)
else()
    set(RUST_TARGET i686-pc-windows-msvc)
endif()

set(RUST_TARGET_DIR "${CMAKE_BINARY_DIR}/rust")
set(RUST_PROFILE "$<IF:$<CONFIG:Release>,release,debug>")
set(RUST_OUTPUT_DIR "${RUST_TARGET_DIR}/${RUST_TARGET}/${RUST_PROFILE}")

add_custom_target(cpprustser_rust
    COMMAND cargo build
        --manifest-path "${CMAKE_SOURCE_DIR}/Cargo.toml"
        --target-dir "${RUST_TARGET_DIR}"
        --target "${RUST_TARGET}"
        --profile "$<IF:$<CONFIG:Release>,release,dev>"
    WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
    COMMENT "Building Rust cdylib for ${RUST_TARGET}"
    VERBATIM
)

add_executable(cpprustser main.cpp example.h cpp_rs_serde.h cpp_rs_reflect.h)
add_dependencies(cpprustser cpprustser_rust)
target_link_libraries(cpprustser PRIVATE "${RUST_OUTPUT_DIR}/cpprustser_lib.dll.lib")
add_custom_command(TARGET cpprustser POST_BUILD
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
        "${RUST_OUTPUT_DIR}/cpprustser_lib.dll"
        "$<TARGET_FILE_DIR:cpprustser>"
    VERBATIM
)

include(CTest)
if(BUILD_TESTING)
    add_executable(type_name_test tests/type_name.cpp)
    target_include_directories(type_name_test PRIVATE "${CMAKE_SOURCE_DIR}")
    add_test(NAME type_name COMMAND type_name_test)
endif()
