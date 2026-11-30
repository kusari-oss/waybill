# No ZLIBConfigVersion.cmake on purpose: no installed-library record, so
# pairing (spec 1614) does not absorb the search and only the ranking decides.
add_library(ZLIB::ZLIB INTERFACE IMPORTED)
get_filename_component(_z "${CMAKE_CURRENT_LIST_DIR}/../../.." ABSOLUTE)
set_target_properties(ZLIB::ZLIB PROPERTIES INTERFACE_INCLUDE_DIRECTORIES "${_z}/include")
