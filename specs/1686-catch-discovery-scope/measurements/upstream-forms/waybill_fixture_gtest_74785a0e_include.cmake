if(EXISTS "<WORK>/build/waybill_fixture_gtest")
  if(NOT EXISTS "<WORK>/build/waybill_fixture_gtest_74785a0e_tests.cmake" OR
     NOT "<WORK>/build/waybill_fixture_gtest_74785a0e_tests.cmake" IS_NEWER_THAN "<WORK>/build/waybill_fixture_gtest" OR
     NOT "<WORK>/build/waybill_fixture_gtest_74785a0e_tests.cmake" IS_NEWER_THAN "${CMAKE_CURRENT_LIST_FILE}")
    include("<WORK>/build/waybill_fixture_gtest_74785a0e_discovery.cmake")
  endif()
endif()
if(EXISTS "<WORK>/build/waybill_fixture_gtest_74785a0e_tests.cmake")
  include("<WORK>/build/waybill_fixture_gtest_74785a0e_tests.cmake")
else()
  add_test(waybill_fixture_gtest_NOT_BUILT waybill_fixture_gtest_NOT_BUILT)
endif()
