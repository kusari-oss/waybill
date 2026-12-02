# Installs only a package config, at <prefix>/lib/cmake/Sub (no headers), so the
# only thing under <build>/include is the top project's generated header.
cmake_minimum_required(VERSION 3.24)
project(Sub LANGUAGES NONE)
file(WRITE ${CMAKE_BINARY_DIR}/SubConfig.cmake "# fixture\n")
install(FILES ${CMAKE_BINARY_DIR}/SubConfig.cmake DESTINATION lib/cmake/Sub)
