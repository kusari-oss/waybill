//! Spec 1686 (#1574): the one discovery-script shape an installed CTest
//! file's `include()` may be read through.
//!
//! HIP installs its Catch2 tests with a CTest file that only `include()`s
//! one script per executable (`share/hip/catch_tests/script/<S>_include.cmake`).
//! Every measured script (54 of 54 on the ROCm SDK,
//! `specs/1686-catch-discovery-scope/measurements/census.md`) begins:
//!
//! ```cmake
//! file(REAL_PATH ${CMAKE_CURRENT_LIST_FILE} FULL_FILE_PATH)
//! get_filename_component(CTEST_CURRENT_DIR ${FULL_FILE_PATH} DIRECTORY)
//! file(REAL_PATH ${CTEST_CURRENT_DIR}/.. EXE_PATH)
//! ```
//!
//! and names its executable once, `catch_discover_tests_impl(TEST_EXECUTABLE
//! ${EXE_PATH}/<name> …)`, which is `<script dir>/../<name>`.
//!
//! This is recognition, not evaluation (FR-003). The three commands must be
//! the script's first three; their variables must not be bound again; and
//! `TEST_EXECUTABLE` must appear exactly once, in that call, naming a plain
//! file. Nothing else in the script is read. Any deviation is `None`, and the
//! `include()` stays unresolved. Upstream CMake's own Catch2 and GoogleTest
//! scripts name absolute build-tree paths and never match
//! (`measurements/upstream-forms/`).

use super::cmake_version::{commands, strip_comments, Arg};

/// The name of the executable a recognised discovery script names, relative
/// to the script's real directory's parent; `None` for any other script.
pub(crate) fn recognise(text: &str) -> Option<String> {
    let text = strip_comments(text);
    let cmds = commands(&text);
    let [(c1, a1), (c2, a2), (c3, a3), rest @ ..] = cmds.as_slice() else {
        return None;
    };
    // file(REAL_PATH ${CMAKE_CURRENT_LIST_FILE} <A>)
    let a = match (lower(c1).as_str(), words(a1).as_slice()) {
        ("file", [k, src, v]) if k.eq_ignore_ascii_case("REAL_PATH") && *src == "${CMAKE_CURRENT_LIST_FILE}" => *v,
        _ => return None,
    };
    // get_filename_component(<B> ${<A>} DIRECTORY)
    let b = match (lower(c2).as_str(), words(a2).as_slice()) {
        ("get_filename_component", [v, src, k]) if k.eq_ignore_ascii_case("DIRECTORY") && *src == reference(a) => *v,
        _ => return None,
    };
    // file(REAL_PATH ${<B>}/.. <C>)
    let c = match (lower(c3).as_str(), words(a3).as_slice()) {
        ("file", [k, src, v]) if k.eq_ignore_ascii_case("REAL_PATH") && *src == format!("{}/..", reference(b)) => *v,
        _ => return None,
    };
    if !identifier(a) || !identifier(b) || !identifier(c) || a == b || b == c || a == c {
        return None;
    }
    // CMake does not expand variables inside bracket arguments, and the
    // tokeniser drops the brackets: confirm on the text that none of the
    // three is bracketed.
    if !head_unbracketed(&text) {
        return None;
    }
    // No later command binds <A>, <B> or <C>: a bare word is how a command
    // names an output variable.
    if rest.iter().any(|(_, args)| args.iter().any(|w| w.text == a || w.text == b || w.text == c)) {
        return None;
    }
    // Exactly one TEST_EXECUTABLE in the script, inside catch_discover_tests_impl.
    let mut named: Option<String> = None;
    for (cmd, args) in rest {
        for (i, w) in args.iter().enumerate() {
            if w.text != "TEST_EXECUTABLE" {
                continue;
            }
            if named.is_some() || !cmd.eq_ignore_ascii_case("catch_discover_tests_impl") {
                return None;
            }
            let value = args.get(i + 1)?.text.as_str();
            let name = value.strip_prefix(&format!("{}/", reference(c)))?;
            named = Some(name.to_string());
        }
    }
    let name = named.filter(|n| plain_name(n))?;
    // The value must not be a bracket argument either.
    let written = format!("TEST_EXECUTABLE {}/{name}", reference(c));
    let unquoted = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !unquoted.contains(&written) && !unquoted.contains(&format!("TEST_EXECUTABLE \"{}/{name}\"", reference(c))) {
        return None;
    }
    Some(name)
}

fn lower(s: &str) -> String {
    s.to_ascii_lowercase()
}

fn words(args: &[Arg]) -> Vec<&str> {
    args.iter().map(|a| a.text.as_str()).collect()
}

fn reference(var: &str) -> String {
    format!("${{{var}}}")
}

fn identifier(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Research R3: non-empty, none of `/ $ ; < >`, not `.` or `..`.
fn plain_name(n: &str) -> bool {
    !n.is_empty() && n != "." && n != ".." && !n.contains(['/', '$', ';', '<', '>'])
}

/// Whether the text up to the end of the third command holds no bracket
/// argument (`[[`, `[=`).
fn head_unbracketed(text: &str) -> bool {
    let mut closes = 0;
    let mut end = text.len();
    let mut depth = 0usize;
    for (i, ch) in text.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    closes += 1;
                    if closes == 3 {
                        end = i;
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    let head = &text[..end];
    !head.contains("[[") && !head.contains("[=")
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// The measured shape (census.md), with `RTC` as the executable.
    const HIP: &str = r#"
file(REAL_PATH ${CMAKE_CURRENT_LIST_FILE} FULL_FILE_PATH)
get_filename_component(CTEST_CURRENT_DIR ${FULL_FILE_PATH} DIRECTORY)
file(REAL_PATH ${CTEST_CURRENT_DIR}/.. EXE_PATH)

set(LIB_PATH ${EXE_PATH}/../../../lib)
file(GLOB HIP_LIBS "${LIB_PATH}/libamdhip64*")
if(HIP_LIBS)
    set(LIB_PATH ${LIB_PATH} ${LIB_PATH}/rocm_sysdeps/lib)
else()
    set(LIB_PATH "/opt/rocm/lib")
endif()

# File has been updated by hip-tests/catch folder for portability
if(EXISTS "RTC")
  if(NOT EXISTS "RTC-b12d07c_tests.cmake" OR
     NOT "RTC-b12d07c_tests.cmake" IS_NEWER_THAN "RTC" OR
     NOT "RTC-b12d07c_tests.cmake" IS_NEWER_THAN "${CMAKE_CURRENT_LIST_FILE}")
    include("${CTEST_CURRENT_DIR}/CatchAddTests.cmake")
    catch_discover_tests_impl(
      TEST_EXECUTABLE  ${EXE_PATH}/RTC
      TEST_EXECUTOR [==[]==]
      TEST_WORKING_DIR  ${EXE_PATH}
      TEST_SPEC [==[]==]
      TEST_EXTRA_ARGS [==[]==]
      TEST_PROPERTIES [==[SKIP_RETURN_CODE;4]==]
      TEST_PREFIX [==[]==]
      TEST_SUFFIX [==[]==]
      TEST_LIST [==[RTC_TESTS]==]
      TEST_REPORTER [==[]==]
      TEST_OUTPUT_DIR [==[]==]
      TEST_OUTPUT_PREFIX [==[]==]
      TEST_OUTPUT_SUFFIX [==[]==]
      CTEST_FILE ${CTEST_CURRENT_DIR}/RTC-b12d07c_tests.cmake
      TEST_DL_PATHS  ${LIB_PATH}
      TEST_DL_FRAMEWORK_PATHS [==[]==]
      ADD_TAGS_AS_LABELS [==[TRUE]==]
    )
  endif()
  include("${CTEST_CURRENT_DIR}/RTC-b12d07c_tests.cmake")
else()
  add_test(RTC_NOT_BUILT RTC_NOT_BUILT)
endif()
"#;

    #[test]
    fn s1686_recognise_the_measured_shape() {
        assert_eq!(recognise(HIP), Some("RTC".to_string()));
    }

    #[test]
    fn s1686_recognise_command_names_in_any_case() {
        let t = HIP
            .replacen("file(REAL_PATH ${CMAKE", "FILE(real_path ${CMAKE", 1)
            .replacen("get_filename_component(", "GET_FILENAME_COMPONENT(", 1);
        assert_eq!(recognise(&t), Some("RTC".to_string()));
    }

    #[test]
    fn s1686_recognise_quoted_arguments() {
        let t = HIP.replacen("${EXE_PATH}/RTC\n", "\"${EXE_PATH}/RTC\"\n", 1);
        assert_eq!(recognise(&t), Some("RTC".to_string()));
    }

    fn rejects(t: &str, why: &str) {
        assert_eq!(recognise(t), None, "{why}");
    }

    #[test]
    fn s1686_recognise_rejects_every_deviation() {
        rejects(&format!("set(X 1)\n{HIP}"), "a command before the three");
        rejects(
            &HIP.replacen(
                "get_filename_component(CTEST_CURRENT_DIR ${FULL_FILE_PATH} DIRECTORY)\nfile(REAL_PATH ${CTEST_CURRENT_DIR}/.. EXE_PATH)",
                "file(REAL_PATH ${CTEST_CURRENT_DIR}/.. EXE_PATH)\nget_filename_component(CTEST_CURRENT_DIR ${FULL_FILE_PATH} DIRECTORY)",
                1,
            ),
            "the three reordered",
        );
        rejects(&HIP.replacen("set(LIB_PATH ${EXE_PATH}/../../../lib)", "set(EXE_PATH /elsewhere)", 1), "<C> rebound");
        rejects(&HIP.replacen("set(LIB_PATH ${EXE_PATH}/../../../lib)", "set(FULL_FILE_PATH x)", 1), "<A> rebound");
        rejects(
            &HIP.replacen("TEST_EXECUTOR [==[]==]", "TEST_EXECUTABLE ${EXE_PATH}/Other", 1),
            "two TEST_EXECUTABLEs",
        );
        rejects(&HIP.replacen("${EXE_PATH}/RTC\n", "${EXE_PATH}/${X}\n", 1), "${} in the name");
        rejects(&HIP.replacen("${EXE_PATH}/RTC\n", "/opt/rocm/RTC\n", 1), "an absolute name");
        rejects(&HIP.replacen("${EXE_PATH}/RTC\n", "${EXE_PATH}/sub/RTC\n", 1), "a name with /");
        rejects(&HIP.replacen("${EXE_PATH}/RTC\n", "${EXE_PATH}/..\n", 1), "a name of ..");
        rejects(&HIP.replacen("${EXE_PATH}/RTC\n", "${OTHER}/RTC\n", 1), "a variable the three did not bind");
        rejects(&HIP.replacen("catch_discover_tests_impl(", "gtest_discover_tests_impl(", 1), "another _impl command");
        rejects(
            &HIP.replacen("${CMAKE_CURRENT_LIST_FILE} FULL_FILE_PATH", "[==[${CMAKE_CURRENT_LIST_FILE}]==] FULL_FILE_PATH", 1),
            "a bracket argument among the three",
        );
        rejects(&HIP.replacen("${EXE_PATH}/RTC\n", "[==[${EXE_PATH}/RTC]==]\n", 1), "a bracketed TEST_EXECUTABLE value");
        rejects(&HIP.replacen("file(REAL_PATH ${CTEST_CURRENT_DIR}/.. EXE_PATH)", "file(REAL_PATH ${CTEST_CURRENT_DIR} EXE_PATH)", 1), "no /..");
        rejects("", "an empty script");
    }

    /// Upstream Catch2's PRE_TEST script (`measurements/upstream-forms/`):
    /// an absolute build-tree path, no derivation.
    #[test]
    fn s1686_recognise_rejects_upstream_catch2() {
        let up = include_str!("../../../../../specs/1686-catch-discovery-scope/measurements/upstream-forms/waybill_fixture_catch-b12d07c_include.cmake");
        assert_eq!(recognise(up), None);
        let gt = include_str!("../../../../../specs/1686-catch-discovery-scope/measurements/upstream-forms/waybill_fixture_gtest_74785a0e_include.cmake");
        assert_eq!(recognise(gt), None);
    }
}
