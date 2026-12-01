# Spec 1677 US1 shape (c'), same owner: an ExternalProject declared through a
# wrapper, named from a mixed-case archive (`ZLib@1.3`). Its PURL,
# pkg:generic/ZLib@1.3, sorts before the search's pkg:generic/zlib, so it would
# win the rank-1 tie (research R1). Literal URL, local copy (analyze H1).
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
my_fetch(zlibdep https://example.invalid/releases/ZLib-1.3.tar.gz)
ExternalProject_Get_Property(zlibdep SOURCE_DIR)
# a.c compiles against the fetched source (rule 2); b.c against the installed prefix (rule 3).
add_library(app STATIC a.c b.c)
target_include_directories(app PRIVATE ${SOURCE_DIR}/include)
target_link_libraries(app PRIVATE ZLIB::ZLIB)
add_dependencies(app zlibdep)
