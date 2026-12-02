# Spec 1673 US3 (c), control: ExternalProject_Add(zlib ...), which R7.1 pairs
# with find_package(ZLIB). The download is a local copy.
cmake_minimum_required(VERSION 3.24)
project(us3 LANGUAGES C)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
include(ExternalProject)
# ZLIB is installed outside the source tree (CMAKE_PREFIX_PATH, set by inner.sh),
# so its config file is not one the tree provides (spec 1614 R9) and the
# find_package search survives as a component beside the fetch.
find_package(ZLIB CONFIG REQUIRED)
ExternalProject_Add(zlib
  URL https://example.invalid/releases/zlib-1.3.tar.gz
  DOWNLOAD_COMMAND ${CMAKE_COMMAND} -E copy_directory ${DEPS}/zlib-1.3 <SOURCE_DIR>
  CONFIGURE_COMMAND ""
  BUILD_COMMAND ""
  INSTALL_COMMAND "")
ExternalProject_Get_Property(zlib SOURCE_DIR)
# a.c compiles against the fetched source; b.c against the installed prefix.
add_library(app STATIC a.c b.c)
target_include_directories(app PRIVATE ${SOURCE_DIR}/include)
target_link_libraries(app PRIVATE ZLIB::ZLIB)
add_dependencies(app zlib)
