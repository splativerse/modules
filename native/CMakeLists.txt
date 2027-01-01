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
if(SPLAT_NATIVE_SURFACE)
    list(APPEND features habitat)
endif()
if(TARGET life_occurrence)
    list(APPEND features biosphere)
endif()
if(BODIES_NATIVE_PATCH)
    list(APPEND features patch)
    set(height_package --package planet-height)
endif()
if(SPLAT_STUDIES)
    list(APPEND features shaders)
    set(shader_package --package splat-shaders)
endif()
list(JOIN features "," selected)
set(target_dir "${CMAKE_CURRENT_BINARY_DIR}/cargo")
set(archive "${target_dir}/release/${CMAKE_STATIC_LIBRARY_PREFIX}splat_native${CMAKE_STATIC_LIBRARY_SUFFIX}")
add_custom_target(build_splat_native
    COMMAND "${CMAKE_COMMAND}" -E env "SPLAT_STUDIES=${SPLAT_STUDIES}"
            "${SPLAT_CARGO}" build --release --locked --package splat-native ${height_package} ${shader_package}
            --features "${selected}" --target-dir "${target_dir}"
    WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}"
    BYPRODUCTS "${archive}"
    VERBATIM)
if(BODIES_NATIVE_PATCH)
    set(height_lib "${CMAKE_SHARED_LIBRARY_PREFIX}planet_height${CMAKE_SHARED_LIBRARY_SUFFIX}")
    add_custom_command(TARGET build_splat_native POST_BUILD
        COMMAND "${CMAKE_COMMAND}" -E make_directory "${CMAKE_RUNTIME_OUTPUT_DIRECTORY}"
        COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${target_dir}/release/${height_lib}"
                "${CMAKE_RUNTIME_OUTPUT_DIRECTORY}/${height_lib}"
        VERBATIM)
endif()
if(SPLAT_STUDIES)
    set(tool "splat-shaders${CMAKE_EXECUTABLE_SUFFIX}")
    add_custom_command(TARGET build_splat_native POST_BUILD
        COMMAND "${CMAKE_COMMAND}" -E make_directory "${CMAKE_RUNTIME_OUTPUT_DIRECTORY}"
        COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${target_dir}/release/${tool}"
                "${CMAKE_RUNTIME_OUTPUT_DIRECTORY}/${tool}"
        VERBATIM)
endif()
add_library(splat_native STATIC IMPORTED GLOBAL)
set_target_properties(splat_native PROPERTIES IMPORTED_LOCATION "${archive}")
target_link_libraries(splat_native INTERFACE Threads::Threads ${CMAKE_DL_LIBS})
add_dependencies(splat_native build_splat_native)
