# Spec 1673 US3 (b): an ExternalProject whose name the reader cannot expand
# (computed by string()), so the component takes the GitHub repository name.
# The download is a local copy: the repository is never fetched.
cmake_minimum_required(VERSION 3.24)
project(us3 LANGUAGES C)
string(TOLOWER "ZLIBDEP" DEPNAME)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
include(ExternalProject)
# ZLIB is installed outside the source tree (CMAKE_PREFIX_PATH, set by inner.sh),
# so its config file is not one the tree provides (spec 1614 R9) and the
# find_package search survives as a component beside the fetch.
find_package(ZLIB CONFIG REQUIRED)
ExternalProject_Add(${DEPNAME}
  GIT_REPOSITORY https://github.com/madler/zlib.git
  GIT_TAG v1.3
  UPDATE_COMMAND ""
  DOWNLOAD_COMMAND ${CMAKE_COMMAND} -E copy_directory ${DEPS}/zlib-1.3 <SOURCE_DIR>
  CONFIGURE_COMMAND ""
  BUILD_COMMAND ""
  INSTALL_COMMAND "")
ExternalProject_Get_Property(${DEPNAME} SOURCE_DIR)
# a.c compiles against the fetched source; b.c against the installed prefix.
add_library(app STATIC a.c b.c)
target_include_directories(app PRIVATE ${SOURCE_DIR}/include)
target_link_libraries(app PRIVATE ZLIB::ZLIB)
add_dependencies(app ${DEPNAME})
