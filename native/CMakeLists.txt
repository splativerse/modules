# Cargo owns dependency tracking. Both C++ adapters share one Rust archive.
if(TARGET splat_native)
    return()
endif()
find_package(Threads REQUIRED)
find_program(SPLAT_CARGO cargo)
if(NOT SPLAT_CARGO)
    message(FATAL_ERROR "The selected Rust providers require Cargo")
endif()
set(features "")
if(TARGET life_community)
    list(APPEND features habitat)
endif()
if(BODIES_NATIVE_PATCH)
    list(APPEND features patch)
endif()
list(JOIN features "," selected)
set(target_dir "${CMAKE_CURRENT_BINARY_DIR}/cargo")
set(archive "${target_dir}/release/${CMAKE_STATIC_LIBRARY_PREFIX}splat_native${CMAKE_STATIC_LIBRARY_SUFFIX}")
add_custom_target(build_splat_native
    COMMAND "${SPLAT_CARGO}" build --release --locked --package splat-native --features "${selected}" --target-dir "${target_dir}"
    WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}"
    BYPRODUCTS "${archive}"
    VERBATIM)
add_library(splat_native STATIC IMPORTED GLOBAL)
set_target_properties(splat_native PROPERTIES IMPORTED_LOCATION "${archive}")
target_link_libraries(splat_native INTERFACE Threads::Threads ${CMAKE_DL_LIBS})
add_dependencies(splat_native build_splat_native)
