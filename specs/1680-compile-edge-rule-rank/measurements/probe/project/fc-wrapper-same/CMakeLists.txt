# Spec 1680 US1 shape (b), same owner: a FetchContent declared through a wrapper
# (spec 1539), so the reader names the entry from the archive (`zlib@1.3`) while
# the declared name is `zlibdep`. R7.1 pairs searches by declared name, so
# find_package(ZLIB) is not paired and both survive. The URL is literal so the
# reader can read its version (analyze H1); DOWNLOAD_COMMAND copies a local
# directory, so nothing is fetched.
cmake_minimum_required(VERSION 3.24)
project(us1 LANGUAGES C)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
include(FetchContent)
function(my_fetch name url)
  FetchContent_Declare(${name}
    URL ${url}
    DOWNLOAD_COMMAND ${CMAKE_COMMAND} -E copy_directory ${DEPS}/zlib-1.3 <SOURCE_DIR>)
  FetchContent_MakeAvailable(${name})
endfunction()
# ZLIB is installed outside the source tree (CMAKE_PREFIX_PATH, set by inner.sh).
find_package(ZLIB CONFIG REQUIRED)
my_fetch(zlibdep https://example.invalid/releases/zlib-1.3.tar.gz)
FetchContent_GetProperties(zlibdep)
# a.c compiles against the fetched source (rule 1); b.c against the installed
# prefix (rule 3), the include that reaches the tie.
add_library(app STATIC a.c b.c)
target_include_directories(app PRIVATE ${zlibdep_SOURCE_DIR}/include)
target_link_libraries(app PRIVATE ZLIB::ZLIB)
