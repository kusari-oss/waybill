# Spec 1673 US3 (a): an ExternalProject named foo_ep whose archive is zlib-1.3,
# so name_from_archive names the component zlib while R7.1 keys on foo_ep.
# The download is a local copy: the URL is never fetched.
cmake_minimum_required(VERSION 3.24)
project(us3 LANGUAGES C)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
include(ExternalProject)
list(APPEND CMAKE_PREFIX_PATH "${CMAKE_SOURCE_DIR}/sysroot")
find_package(ZLIB CONFIG REQUIRED)
ExternalProject_Add(foo_ep
  URL https://example.invalid/releases/zlib-1.3.tar.gz
  DOWNLOAD_COMMAND ${CMAKE_COMMAND} -E copy_directory ${DEPS}/zlib-1.3 <SOURCE_DIR>
  CONFIGURE_COMMAND ""
  BUILD_COMMAND ""
  INSTALL_COMMAND "")
ExternalProject_Get_Property(foo_ep SOURCE_DIR)
# a.c compiles against the fetched source; b.c against the installed prefix.
add_library(app STATIC a.c b.c)
target_include_directories(app PRIVATE ${SOURCE_DIR}/include)
target_link_libraries(app PRIVATE ZLIB::ZLIB)
add_dependencies(app foo_ep)
