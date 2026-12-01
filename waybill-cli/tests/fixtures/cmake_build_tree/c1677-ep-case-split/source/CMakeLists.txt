# Spec 1677 US1 shape (c'), split owner: as ep-case-same, but the fetch is
# declared by a sub-project; the top project compiles only the installed prefix.
cmake_minimum_required(VERSION 3.24)
project(us1 LANGUAGES C)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
include(ExternalProject)
function(my_fetch name url)
  ExternalProject_Add(${name}
    URL ${url}
    DOWNLOAD_COMMAND ${CMAKE_COMMAND} -E copy_directory ${DEPS}/zlib-1.3 <SOURCE_DIR>
    UPDATE_COMMAND ""
    CONFIGURE_COMMAND ""
    BUILD_COMMAND ""
    INSTALL_COMMAND "")
endfunction()
find_package(ZLIB CONFIG REQUIRED)
add_subdirectory(sub)
add_library(app STATIC b.c)
target_link_libraries(app PRIVATE ZLIB::ZLIB)
