# Installs headers and a package config into a dedicated staging prefix.
cmake_minimum_required(VERSION 3.24)
project(Sub LANGUAGES NONE)
file(WRITE ${CMAKE_BINARY_DIR}/SubConfig.cmake "# fixture\n")
install(FILES ${CMAKE_BINARY_DIR}/SubConfig.cmake DESTINATION lib/cmake/Sub)
install(DIRECTORY include/ DESTINATION include)
