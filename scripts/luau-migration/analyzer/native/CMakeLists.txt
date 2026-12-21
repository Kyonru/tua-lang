cmake_minimum_required(VERSION 3.20)
project(TuaLuauNative LANGUAGES C CXX)

# All source/materialization is explicit and offline. No FetchContent, source
# mutation, package installation, or network use in the native build.
foreach(path TUA_PINNED_LUAU TUA_CONTEXT_DIR TUA_READONLY_DIR TUA_JSON_INCLUDE TUA_OUTPUT_DIR)
    if(NOT IS_ABSOLUTE "${${path}}")
        message(FATAL_ERROR "Missing absolute ${path}; use build_native.py")
    endif()
endforeach()

set(TUA_ORIGINAL_SOLVER "${TUA_PINNED_LUAU}/Analysis/src/ConstraintSolver.cpp")
set(TUA_CONTEXT_SOLVER "${TUA_CONTEXT_DIR}/Analysis/src/ConstraintSolver.cpp")
set(TUA_ORIGINAL_CHECKER "${TUA_PINNED_LUAU}/Analysis/src/TypeChecker2.cpp")
set(TUA_CONTEXT_CHECKER "${TUA_CONTEXT_DIR}/Analysis/src/TypeChecker2.cpp")
set(TUA_ORIGINAL_TYPE_FUNCTIONS "${TUA_PINNED_LUAU}/Analysis/src/BuiltinTypeFunctions.cpp")
set(TUA_CONTEXT_TYPE_FUNCTIONS "${TUA_CONTEXT_DIR}/Analysis/src/BuiltinTypeFunctions.cpp")
set(TUA_ORIGINAL_UNIFIER "${TUA_PINNED_LUAU}/Analysis/src/Unifier2.cpp")
set(TUA_CONTEXT_UNIFIER "${TUA_CONTEXT_DIR}/Analysis/src/Unifier2.cpp")
set(TUA_ORIGINAL_PARSER "${TUA_PINNED_LUAU}/Ast/src/Parser.cpp")
set(TUA_CONTEXT_PARSER "${TUA_CONTEXT_DIR}/Ast/src/Parser.cpp")
set(TUA_ORIGINAL_TYPE_UTILS "${TUA_PINNED_LUAU}/Analysis/src/TypeUtils.cpp")
set(TUA_CONTEXT_TYPE_UTILS "${TUA_CONTEXT_DIR}/Analysis/src/TypeUtils.cpp")
set(TUA_ORIGINAL_FRONTEND "${TUA_PINNED_LUAU}/Analysis/src/Frontend.cpp")
set(TUA_CONTEXT_FRONTEND "${TUA_CONTEXT_DIR}/Analysis/src/Frontend.cpp")
set(TUA_CONTEXT_GENERATOR "${TUA_CONTEXT_DIR}/Analysis/src/ConstraintGenerator.cpp")
set(TUA_CONTEXT_SUBTYPING "${TUA_CONTEXT_DIR}/Analysis/src/Subtyping.cpp")
file(SHA256 "${TUA_ORIGINAL_PARSER}" original_parser_sha)
file(SHA256 "${TUA_CONTEXT_PARSER}" context_parser_sha)
file(SHA256 "${TUA_ORIGINAL_UNIFIER}" original_unifier_sha)
file(SHA256 "${TUA_CONTEXT_UNIFIER}" context_unifier_sha)
file(SHA256 "${TUA_ORIGINAL_SOLVER}" original_sha)
file(SHA256 "${TUA_CONTEXT_SOLVER}" context_sha)
file(SHA256 "${TUA_ORIGINAL_CHECKER}" original_checker_sha)
file(SHA256 "${TUA_CONTEXT_CHECKER}" context_checker_sha)
file(SHA256 "${TUA_ORIGINAL_TYPE_FUNCTIONS}" original_type_functions_sha)
file(SHA256 "${TUA_CONTEXT_TYPE_FUNCTIONS}" context_type_functions_sha)
file(SHA256 "${TUA_CONTEXT_DIR}/Analysis/include/Luau/MagicFunctionExpectedArguments.h" context_header_sha)
file(SHA256 "${TUA_CONTEXT_DIR}/Analysis/include/Luau/MagicFunctionOrderedArguments.h" ordered_header_sha)
file(SHA256 "${TUA_CONTEXT_DIR}/Analysis/include/Luau/MagicFunctionContextualAssignment.h" assignment_header_sha)
file(SHA256 "${TUA_ORIGINAL_TYPE_UTILS}" original_type_utils_sha)
file(SHA256 "${TUA_CONTEXT_TYPE_UTILS}" context_type_utils_sha)
file(SHA256 "${TUA_ORIGINAL_FRONTEND}" original_frontend_sha)
file(SHA256 "${TUA_CONTEXT_FRONTEND}" context_frontend_sha)
file(SHA256 "${TUA_PINNED_LUAU}/Analysis/include/Luau/Frontend.h" original_frontend_header_sha)
file(SHA256 "${TUA_CONTEXT_DIR}/Analysis/include/Luau/Frontend.h" context_frontend_header_sha)
file(SHA256 "${TUA_PINNED_LUAU}/Analysis/include/Luau/Module.h" original_module_header_sha)
file(SHA256 "${TUA_CONTEXT_DIR}/Analysis/include/Luau/Module.h" context_module_header_sha)
file(SHA256 "${TUA_PINNED_LUAU}/Analysis/include/Luau/Error.h" original_error_header_sha)
file(SHA256 "${TUA_CONTEXT_DIR}/Analysis/include/Luau/Error.h" context_error_header_sha)
if(NOT original_frontend_sha STREQUAL "40f524be83bb3c150262cf2e137c795e326bd399dfc0015e75d57ca37bcdde9f" OR
   NOT context_frontend_sha STREQUAL "606caaabf30c69bf0fc860c815f1f7fc9bed483259f59ddf1728dc604a41c6bd" OR
   NOT original_frontend_header_sha STREQUAL "621e4146c33d2ed0ff5b18cdd47f3c4514be37a9e9d9d27d9cc6b3aa46f6f50c" OR
   NOT context_frontend_header_sha STREQUAL "c7a15ef0aab8f61ef1956f55b77c93193ef9b2531a804ea179b14062106eba79" OR
   NOT original_module_header_sha STREQUAL "8611188eefff5c44b260babb27878ec30d9c2fde5030ea67e8947492297a7e10" OR
   NOT context_module_header_sha STREQUAL "7d99bc08422fb76ef56636e114fd875757c49f1206e0177e267213eec7c22ef8")
    message(FATAL_ERROR "Pinned checked Frontend sources differ; use verified preparation")
endif()
if(NOT original_type_utils_sha STREQUAL "b105bc9a6d764cc7d5a0b5d74b5019139d2687894128115cd272b0ca72d60967" OR
   NOT context_type_utils_sha STREQUAL "b1dbd2c99bc033b0f5f67b069385b657b39b09351452b65320de072112d7aee4")
    message(FATAL_ERROR "Pinned sequence literal context source differs; use verified preparation")
endif()
if(NOT original_parser_sha STREQUAL "fb0a18920c40708b89416c56c9455bd011955697f2d2d49ca61bac781a451f13" OR
   NOT context_parser_sha STREQUAL "0e0834dce444fa67ac45b6229033fc056dbeff521819621235559d69e040f5d0")
    message(FATAL_ERROR "Pinned table type recovery parser source differs; use verified preparation")
endif()
if(NOT original_unifier_sha STREQUAL "2c4daf2695580ee26f79072b7255fbd266bc8a187418f5a6b2b70ffe0ff08698" OR
   NOT context_unifier_sha STREQUAL "04599452bc73f7ca10dcecd94c72109a91e02f7110c55bfe3fbc8de3a71667a4")
    message(FATAL_ERROR "Pinned late generic-bound unifier source differs; use verified preparation")
endif()
if(NOT original_checker_sha STREQUAL "819df578e4eed68cc013c997baa5ae57bacd0701f53b8671d85fa8b94e577ff5" OR
   NOT context_checker_sha STREQUAL "310629e31347eb44b197dbca1069b06afca1431d5142623271a63379e0ec2af5" OR
   NOT original_error_header_sha STREQUAL "54a07e3789bf36e3ad5062e64729037f170b2dccaed434c53f52c5d148f5c7b8" OR
   NOT context_error_header_sha STREQUAL "c2284c087d2ffe9b09d19fcf581972839583475f60441c25aba90855602732b4" OR
   NOT original_type_functions_sha STREQUAL "2821921d07efd9b5c688109791de9d0862699032495c97c100a39b5581bb7710" OR
   NOT context_type_functions_sha STREQUAL "f60f207df0e30addb46e27d096201733d23a99b6993d313495f136421dddee34")
    message(FATAL_ERROR "Pinned checker sources differ; use verified preparation")
endif()
if(NOT original_sha STREQUAL "c6b70dc949e2172b27724f04c5d9c5df3d5d1e6c4f5c442e970260ef64167fbe" OR
   NOT context_sha STREQUAL "bc1e1036e85bf824db2d87329fdbde9af24ebc61f314af91418df48801f0ad04" OR
   NOT context_header_sha STREQUAL "4440d2c85183a63a17ec202d79df48ccb1571e0187495d3d324195fcd93eb9b6" OR
   NOT ordered_header_sha STREQUAL "97074be4cbc04ded1ed3a5c4deea2d05e6d056b8d055d04f38ae535df42bcb91" OR
   NOT assignment_header_sha STREQUAL "9ced42ffaa1534ede453b9f792ef2a4bd433f7a18dcdeb5694d5ff1abe4c1631")
    message(FATAL_ERROR "Pinned contextual and generic alias origin solver source differs; use verified preparation")
endif()

# The deep borrowed view uses the existing type-function graph, plus
# marker-specific covariance/escape and declared-view assignment flow.
foreach(name Subtyping Unifier2 ConstraintGenerator)
    file(SHA256 "${TUA_READONLY_DIR}/Analysis/src/${name}.cpp" readonly_${name}_sha)
endforeach()
file(SHA256 "${TUA_PINNED_LUAU}/Analysis/src/Subtyping.cpp" original_subtyping_sha)
file(SHA256 "${TUA_PINNED_LUAU}/Analysis/src/ConstraintGenerator.cpp" original_generator_sha)
if(NOT original_subtyping_sha STREQUAL "8198f6cea4054b524440631e0f17b09471df4ab3187515becf4cdcb38b4e7269" OR
   NOT original_generator_sha STREQUAL "c27292693ea735e108f93f67ecab4b174822386484c0fb5539124539aa012e20" OR
   NOT readonly_Subtyping_sha STREQUAL "eea941aee42f802d79c943938a31c12fcbb4bdc3c469ed74eb44845cc8661f1b" OR
   NOT readonly_Unifier2_sha STREQUAL "17db6b5121c2b2575fc05c6d2fcec364c2fa6e5079efd38cfbdc908cd56b3be4" OR
   NOT readonly_ConstraintGenerator_sha STREQUAL "f6bcaeb31a8677b0e6ced885b10a64c2885bba9576de1ef05b686125ec462d19")
    message(FATAL_ERROR "Pinned readonly borrow preparation differs; use build_native.py")
endif()
file(SHA256 "${TUA_CONTEXT_GENERATOR}" contextual_generator_sha)
if(NOT contextual_generator_sha STREQUAL "665ed133a57048825e1d14f0dd35605148638e0cc0317510dd6cb309b14628d3")
    message(FATAL_ERROR "Pinned contextual record callback preparation differs; use build_native.py")
endif()
file(SHA256 "${TUA_CONTEXT_SUBTYPING}" context_subtyping_sha)
if(NOT context_subtyping_sha STREQUAL "7926e812187ec954a93c97335b83fc743ac4b92bd3071744d10ff24c80e1cc7f")
    message(FATAL_ERROR "Pinned union result cache preparation differs; use build_native.py")
endif()

set(CMAKE_POSITION_INDEPENDENT_CODE ON)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
# Cargo's static hint must not compete with a same-named shared library on
# the linker search path (notably Apple's ld). Ship a static-only directory.
set(CMAKE_ARCHIVE_OUTPUT_DIRECTORY "${TUA_OUTPUT_DIR}/static")
set(CMAKE_LIBRARY_OUTPUT_DIRECTORY "${TUA_OUTPUT_DIR}")
set(CMAKE_RUNTIME_OUTPUT_DIRECTORY "${TUA_OUTPUT_DIR}")
# Use one configured CRT/RTTI ABI for every native translation unit. The
# C ABI owns its result allocations and does not expose a C++ type.
if(MSVC)
    set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>DLL")
    add_compile_options($<$<COMPILE_LANGUAGE:CXX>:/GR>)
else()
    add_compile_options($<$<COMPILE_LANGUAGE:CXX>:-frtti>)
endif()
set(LUAU_BUILD_CLI OFF CACHE BOOL "" FORCE)
set(LUAU_BUILD_TESTS OFF CACHE BOOL "" FORCE)
set(LUAU_BUILD_WEB OFF CACHE BOOL "" FORCE)
set(LUAU_BUILD_SHARED OFF CACHE BOOL "" FORCE)
set(LUAU_EXTERN_C OFF CACHE BOOL "" FORCE)
set(LUAU_STATIC_CRT OFF CACHE BOOL "" FORCE)

add_subdirectory("${TUA_PINNED_LUAU}" upstream EXCLUDE_FROM_ALL)

get_target_property(ast_sources Luau.Ast SOURCES)
set(original_parser_count 0)
foreach(source IN LISTS ast_sources)
    if(source STREQUAL "Ast/src/Parser.cpp" OR source STREQUAL "${TUA_ORIGINAL_PARSER}")
        math(EXPR original_parser_count "${original_parser_count}+1")
    endif()
endforeach()
if(NOT original_parser_count EQUAL 1)
    message(FATAL_ERROR "Pinned Luau.Ast parser layout changed")
endif()
set_source_files_properties("${TUA_ORIGINAL_PARSER}" DIRECTORY "${TUA_PINNED_LUAU}" PROPERTIES HEADER_FILE_ONLY ON)
target_sources(Luau.Ast PRIVATE "${TUA_CONTEXT_PARSER}")

# Compile the copied contextual/ordered solver in the original Analysis target
# instead of relying on archive order or replacing symbols after linking.
# Original pinned source remains untouched and present for M1 controls.
get_target_property(analysis_sources Luau.Analysis SOURCES)
set(original_count 0)
set(original_checker_count 0)
set(original_type_functions_count 0)
set(original_unifier_count 0)
set(original_subtyping_count 0)
set(original_generator_count 0)
set(original_type_utils_count 0)
set(original_frontend_count 0)
foreach(source IN LISTS analysis_sources)
    if(source STREQUAL "Analysis/src/ConstraintSolver.cpp" OR source STREQUAL "${TUA_ORIGINAL_SOLVER}")
        math(EXPR original_count "${original_count}+1")
    endif()
    if(source STREQUAL "Analysis/src/TypeChecker2.cpp" OR source STREQUAL "${TUA_ORIGINAL_CHECKER}")
        math(EXPR original_checker_count "${original_checker_count}+1")
    endif()
    if(source STREQUAL "Analysis/src/BuiltinTypeFunctions.cpp" OR source STREQUAL "${TUA_ORIGINAL_TYPE_FUNCTIONS}")
        math(EXPR original_type_functions_count "${original_type_functions_count}+1")
    endif()
    if(source STREQUAL "Analysis/src/Unifier2.cpp" OR source STREQUAL "${TUA_ORIGINAL_UNIFIER}")
        math(EXPR original_unifier_count "${original_unifier_count}+1")
    endif()
    if(source STREQUAL "Analysis/src/Subtyping.cpp" OR source STREQUAL "${TUA_PINNED_LUAU}/Analysis/src/Subtyping.cpp")
        math(EXPR original_subtyping_count "${original_subtyping_count}+1")
    endif()
    if(source STREQUAL "Analysis/src/ConstraintGenerator.cpp" OR source STREQUAL "${TUA_PINNED_LUAU}/Analysis/src/ConstraintGenerator.cpp")
        math(EXPR original_generator_count "${original_generator_count}+1")
    endif()
    if(source STREQUAL "Analysis/src/TypeUtils.cpp" OR source STREQUAL "${TUA_ORIGINAL_TYPE_UTILS}")
        math(EXPR original_type_utils_count "${original_type_utils_count}+1")
    endif()
    if(source STREQUAL "Analysis/src/Frontend.cpp" OR source STREQUAL "${TUA_ORIGINAL_FRONTEND}")
        math(EXPR original_frontend_count "${original_frontend_count}+1")
    endif()
endforeach()
if(NOT original_count EQUAL 1 OR NOT original_checker_count EQUAL 1 OR NOT original_type_functions_count EQUAL 1 OR NOT original_unifier_count EQUAL 1 OR
   NOT original_subtyping_count EQUAL 1 OR NOT original_generator_count EQUAL 1 OR NOT original_type_utils_count EQUAL 1 OR
   NOT original_frontend_count EQUAL 1)
    message(FATAL_ERROR "Pinned Luau.Analysis layout changed")
endif()
set_source_files_properties("${TUA_ORIGINAL_SOLVER}" "${TUA_ORIGINAL_UNIFIER}" "${TUA_ORIGINAL_CHECKER}" "${TUA_ORIGINAL_TYPE_FUNCTIONS}" "${TUA_ORIGINAL_TYPE_UTILS}" "${TUA_ORIGINAL_FRONTEND}"
    "${TUA_PINNED_LUAU}/Analysis/src/Subtyping.cpp" "${TUA_PINNED_LUAU}/Analysis/src/ConstraintGenerator.cpp"
    DIRECTORY "${TUA_PINNED_LUAU}" PROPERTIES HEADER_FILE_ONLY ON)
target_sources(Luau.Analysis PRIVATE "${TUA_CONTEXT_SOLVER}" "${TUA_CONTEXT_CHECKER}" "${TUA_CONTEXT_TYPE_FUNCTIONS}" "${TUA_CONTEXT_TYPE_UTILS}" "${TUA_CONTEXT_FRONTEND}"
    "${TUA_CONTEXT_SUBTYPING}"
    "${TUA_READONLY_DIR}/Analysis/src/Unifier2.cpp"
    "${TUA_CONTEXT_GENERATOR}")
target_include_directories(Luau.Analysis BEFORE PRIVATE "${TUA_CONTEXT_DIR}/Analysis/include")
# An existing build can have depfiles naming the original headers. Recompile
# every Analysis translation unit when the materialized ABI headers change.
get_target_property(analysis_sources Luau.Analysis SOURCES)
foreach(source IN LISTS analysis_sources)
    if(source MATCHES "\\.cpp$")
        if(NOT IS_ABSOLUTE "${source}")
            set(source "${TUA_PINNED_LUAU}/${source}")
        endif()
        set_property(SOURCE "${source}" DIRECTORY "${TUA_PINNED_LUAU}" APPEND PROPERTY OBJECT_DEPENDS
            "${TUA_CONTEXT_DIR}/Analysis/include/Luau/Frontend.h"
            "${TUA_CONTEXT_DIR}/Analysis/include/Luau/Module.h"
            "${TUA_CONTEXT_DIR}/Analysis/include/Luau/Error.h")
    endif()
endforeach()

set(native_libraries Luau.Analysis Luau.Ast Luau.Config Luau.Compiler Luau.VM Luau.Common)
set(adapter "${CMAKE_CURRENT_SOURCE_DIR}/../adapter.cpp")
set(operations "${CMAKE_CURRENT_SOURCE_DIR}/../../lowering/native_operations.cpp")

function(tua_adapter_options target)
    target_compile_features(${target} PRIVATE cxx_std_17)
    target_compile_definitions(${target} PRIVATE TUA_LUAU_DATAFLOW_OBSERVER TUA_LUAU_CHECKED_IMPORT_INTERFACE)
    if(MSVC)
        # The adapter's instantiated templates exceed standard COFF section limits.
        target_compile_options(${target} PRIVATE /bigobj)
    endif()
    target_include_directories(${target} PRIVATE "${TUA_CONTEXT_DIR}/Analysis/include")
    target_include_directories(${target} SYSTEM PRIVATE "${TUA_JSON_INCLUDE}")
    target_link_libraries(${target} PRIVATE ${native_libraries})
endfunction()

add_library(tua_luau_adapter_objects OBJECT "${adapter}" "${operations}")
target_compile_definitions(tua_luau_adapter_objects PRIVATE TUA_LUAU_OPERATIONS_LIBRARY)
tua_adapter_options(tua_luau_adapter_objects)

add_library(tua_luau_spike STATIC $<TARGET_OBJECTS:tua_luau_adapter_objects>)
target_link_libraries(tua_luau_spike PRIVATE ${native_libraries})

add_library(tua_luau_shared SHARED $<TARGET_OBJECTS:tua_luau_adapter_objects>)
target_link_libraries(tua_luau_shared PRIVATE ${native_libraries})
set_target_properties(tua_luau_shared PROPERTIES OUTPUT_NAME tua_luau_spike WINDOWS_EXPORT_ALL_SYMBOLS ON)
if(WIN32)
    # Avoid colliding with the static Rust-link library name.
    set_target_properties(tua_luau_shared PROPERTIES ARCHIVE_OUTPUT_NAME tua_luau_spike_import
        ARCHIVE_OUTPUT_DIRECTORY "${TUA_OUTPUT_DIR}")
endif()

add_executable(tua-luau-worker "${adapter}" "${operations}")
target_compile_definitions(tua-luau-worker PRIVATE TUA_LUAU_SPIKE_WORKER TUA_LUAU_OPERATIONS_LIBRARY)
tua_adapter_options(tua-luau-worker)
