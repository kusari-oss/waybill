add_library(Foo::foo INTERFACE IMPORTED)
get_filename_component(_foo_prefix "${CMAKE_CURRENT_LIST_DIR}/../../.." ABSOLUTE)
set_target_properties(Foo::foo PROPERTIES INTERFACE_INCLUDE_DIRECTORIES "${_foo_prefix}/include")
