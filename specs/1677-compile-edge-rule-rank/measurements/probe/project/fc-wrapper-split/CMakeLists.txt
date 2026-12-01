# Spec 1677 US1 shape (b), split owner: as fc-wrapper-same, but the fetch is
# declared by a sub-project. The top project declares find_package(ZLIB) and
# compiles only the installed prefix's include (rule 3), so a compile edge from
# the top project to the fetch would be visible (research R3).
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
find_package(ZLIB CONFIG REQUIRED)
add_subdirectory(sub)
add_library(app STATIC b.c)
target_link_libraries(app PRIVATE ZLIB::ZLIB)
