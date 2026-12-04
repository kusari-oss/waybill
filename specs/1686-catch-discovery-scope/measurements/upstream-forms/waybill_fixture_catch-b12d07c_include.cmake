if(EXISTS "<WORK>/build/waybill_fixture_catch")
  if(NOT EXISTS "<WORK>/build/waybill_fixture_catch-b12d07c_tests.cmake" OR
     NOT "<WORK>/build/waybill_fixture_catch-b12d07c_tests.cmake" IS_NEWER_THAN "<WORK>/build/waybill_fixture_catch" OR
     NOT "<WORK>/build/waybill_fixture_catch-b12d07c_tests.cmake" IS_NEWER_THAN "${CMAKE_CURRENT_LIST_FILE}")
    include("<WORK>/src/catch2/CatchAddTests.cmake")
    catch_discover_tests_impl(
      TEST_EXECUTABLE [==[<WORK>/build/waybill_fixture_catch]==]
      TEST_EXECUTOR [==[]==]
      TEST_WORKING_DIR [==[<WORK>/build]==]
      TEST_SPEC [==[]==]
      TEST_EXTRA_ARGS [==[]==]
      TEST_PROPERTIES [==[SKIP_RETURN_CODE;4]==]
      TEST_PREFIX [==[]==]
      TEST_SUFFIX [==[]==]
      TEST_LIST [==[waybill_fixture_catch_TESTS]==]
      TEST_REPORTER [==[]==]
      TEST_OUTPUT_DIR [==[]==]
      TEST_OUTPUT_PREFIX [==[]==]
      TEST_OUTPUT_SUFFIX [==[]==]
      CTEST_FILE [==[<WORK>/build/waybill_fixture_catch-b12d07c_tests.cmake]==]
      TEST_DL_PATHS [==[]==]
      TEST_DL_FRAMEWORK_PATHS [==[]==]
      ADD_TAGS_AS_LABELS [==[FALSE]==]
    )
  endif()
  include("<WORK>/build/waybill_fixture_catch-b12d07c_tests.cmake")
else()
  add_test(waybill_fixture_catch_NOT_BUILT waybill_fixture_catch_NOT_BUILT)
endif()
