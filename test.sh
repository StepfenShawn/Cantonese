#!/usr/bin/env bash
set -u

GREEN=$'\033[32m'
RED=$'\033[31m'
RESET=$'\033[0m'

declare -a groups=() names=() files=() asserts=() expecteds=()

add_case() {
    groups+=("$1")
    names+=("$2")
    files+=("$3")
    asserts+=("$4")
    expecteds+=("$5")
}

# ========== BasicTest ==========
add_case "BasicTest" "test_hello_world" "examples/basic/HelloWorld.cantonese" "eq" $'Hello World!\n'
add_case "BasicTest" "test_assign" "examples/basic/assign.cantonese" "eq" $'1\n3\n'
add_case "BasicTest" "test_comment" "examples/basic/comment.cantonese" "eq" $'Run OK\n'
add_case "BasicTest" "test_assert" "examples/basic/assert.cantonese" "contains" "AssertionError"
add_case "BasicTest" "test_class" "examples/basic/class.cantonese" "eq" $'Duck is swimming\nDuck is sleeping\n公\n'
add_case "BasicTest" "test_callpython" "examples/basic/call_python.cantonese" "eq" $'10\n'
add_case "BasicTest" "test_exit" "examples/basic/exit.cantonese" "eq" $'执行exit\n'
add_case "BasicTest" "test_for" "examples/basic/for.cantonese" "eq" $'1\n2\n3\n4\n1\n2\n3\n'
add_case "BasicTest" "test_function" "examples/basic/function.cantonese" "eq" $'Hello\nHello World1\n'
add_case "BasicTest" "test_if" "examples/basic/if.cantonese" "eq" $'A 係 3\nB 係 1\n'
add_case "BasicTest" "test_import" "examples/basic/import.cantonese" "eq" $'1\n3\n5.0\n1\n测试成功\n'
add_case "BasicTest" "test_lambda" "examples/basic/lambda.cantonese" "eq" $'4\n'
add_case "BasicTest" "test_list" "examples/basic/list.cantonese" "eq" $'[2, 3, 3]\n3\n2\n3\n3\n[]\n'
add_case "BasicTest" "test_match" "examples/basic/match.cantonese" "eq" $'Not found\n'
add_case "BasicTest" "test_raise" "examples/basic/raise.cantonese" "contains" "ImportError"
add_case "BasicTest" "test_set" "examples/basic/set.cantonese" "no_contains_and_non_empty" "濑嘢"
add_case "BasicTest" "test_try_finally" "examples/basic/try_finally.cantonese" "eq" $'揾到NameError\n执手尾: \n1 1\n'
add_case "BasicTest" "test_type" "examples/basic/type.cantonese" "eq" $'<class \'int\'>\n<class \'cantonese_rs.libs.std.impl.Str\'>\n'
add_case "BasicTest" "test_while" "examples/basic/while.cantonese" "eq" $'1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n'

# ========== AlgoTest ==========
add_case "AlgoTest" "test_binary_search" "examples/algorithms/binary_search.cantonese" "eq" $'揾到啦!!!\n揾唔到: (\n'
add_case "AlgoTest" "test_bubble_sort" "examples/algorithms/bubble_sort.cantonese" "eq" $'[11, 12, 22, 25, 34, 64, 90]\n[12, 21, 22, 55, 77, 90, 97]\n'
add_case "AlgoTest" "test_fib" "examples/algorithms/fib.cantonese" "eq" $'55\n1\n'
add_case "AlgoTest" "test_factorial" "examples/algorithms/factorial.cantonese" "eq" $'2\n720\n'
add_case "AlgoTest" "test_fizzbuzz" "examples/algorithms/fizzbuzz.cantonese" "no_contains_and_non_empty" "濑嘢"
add_case "AlgoTest" "test_insert_sort" "examples/algorithms/insert_sort.cantonese" "eq" $'[11, 12, 22, 25, 34, 64, 90]\n[12, 21, 22, 55, 77, 90, 97]\n'
add_case "AlgoTest" "test_linear_search" "examples/algorithms/linear_search.cantonese" "eq" $'揾到啦:)\n揾唔到:(\n'
add_case "AlgoTest" "test_max" "examples/algorithms/max.cantonese" "eq" $'34\n27\n'
add_case "AlgoTest" "test_Tower_of_Hanoi" "examples/algorithms/Tower_of_Hanoi.cantonese" "no_contains_and_non_empty" "濑嘢"
add_case "AlgoTest" "test_climbStairs" "examples/leetcode/climbStairs.cantonese" "no_contains_and_non_empty" "濑嘢"
add_case "AlgoTest" "test_getSum" "examples/leetcode/getSum.cantonese" "no_contains_and_non_empty" "濑嘢"
add_case "AlgoTest" "test_numIdenticalPairs" "examples/leetcode/numIdenticalPairs.cantonese" "no_contains_and_non_empty" "濑嘢"
add_case "AlgoTest" "test_rotateString" "examples/leetcode/rotateString.cantonese" "no_contains_and_non_empty" "濑嘢"
add_case "AlgoTest" "test_singleNumber" "examples/leetcode/singleNumber.cantonese" "no_contains_and_non_empty" "濑嘢"

# ========== MiscTest ==========
add_case "MiscTest" "test_calc_corr" "examples/numerical/calc_corr.cantonese" "eq" $'0.8066499427138474\n'
add_case "MiscTest" "test_Matrix" "examples/numerical/Matrix.cantonese" "eq" $'Matrix: [[1, 1], [2, 2]]\nMatrix: [[2, 2], [3, 3]]\nMatrix: [[3, 3], [5, 5]]\nMatrix: [[3, 3, 3], [6, 6, 6]]\n'
add_case "MiscTest" "test_knn" "examples/machine_learning/KNN.cantonese" "eq" $'动作片\n'
add_case "MiscTest" "test_linear_regression" "examples/machine_learning/linear_regression.cantonese" "eq" $'Linear function is:\ny=0.530960991635149x+189.75347155122432\n667.6183640228585\n'

# ========== LibTest ==========
add_case "LibTest" "test_csv_parse" "examples/lib_sample/csv_parse.cantonese" "eq" $'[\'id\', \'name\', \' age\', \'gender\', \'class_num\']\n[\'1001\', \'张三\', \'18\', \'male\', \'01\']\n[\'1002\', \'李四\', \'19\', \'male\', \'01\']\n[\'1003\', \'王五\', \'19\', \'famale\', \'01\']\n[\'1004\', \'李华\', \'18\', \'male\', \'01\']\n'
add_case "LibTest" "test_file" "examples/lib_sample/file.cantonese" "no_contains_and_non_empty" "濑嘢!"
add_case "LibTest" "test_random" "examples/lib_sample/random.cantonese" "no_contains_and_non_empty" "濑嘢!"
add_case "LibTest" "test_re" "examples/lib_sample/re.cantonese" "eq" $'(0, 3)\nNone\n'

OUT=""

run_example() {
    local path="$1"
    local tmp_out tmp_err tmp_combined tmp_filtered
    tmp_out=$(mktemp)
    tmp_err=$(mktemp)
    tmp_combined=$(mktemp)
    tmp_filtered=$(mktemp)

    python -m cantonese_rs.cantonese "$path" >"$tmp_out" 2>"$tmp_err" || true

    cat "$tmp_out" "$tmp_err" | sed 's/\r$//' >"$tmp_combined"

    awk '
        /found in sys.modules after import of package/ { skip=1; next }
        skip && /warn\(RuntimeWarning\(msg\)\)/      { skip=0; next }
        { skip=0; print }
    ' "$tmp_combined" >"$tmp_filtered"

    OUT=$(
        cat "$tmp_filtered"
        printf x
    )
    OUT=${OUT%x}

    rm -f "$tmp_out" "$tmp_err" "$tmp_combined" "$tmp_filtered"
}

check_assert() {
    local out="$1" atype="$2" exp="$3"
    case "$atype" in
    eq) [[ "$out" == "$exp" ]] ;;
    contains) [[ "$out" == *"$exp"* ]] ;;
    no_contains_and_non_empty) [[ "$out" != *"$exp"* && -n "$out" ]] ;;
    *) return 1 ;;
    esac
}

format_assert() {
    local atype="$1" exp="$2"
    case "$atype" in
    eq) printf 'expect == %q' "$exp" ;;
    contains) printf 'expect contains %q' "$exp" ;;
    no_contains_and_non_empty) printf 'expect not contains %q and non-empty' "$exp" ;;
    esac
}

main() {
    printf 'OK sir! Ready to test!!!\n'

    local passed=0 failed=0
    local total=${#groups[@]}
    local i

    for ((i = 0; i < total; i++)); do
        local g="${groups[$i]}"
        local n="${names[$i]}"
        local f="${files[$i]}"
        local a="${asserts[$i]}"
        local e="${expecteds[$i]}"

        run_example "$f"
        local out="$OUT"

        if check_assert "$out" "$a" "$e"; then
            printf '%sPASS %s/%s %s %s\n' "$GREEN" "$g" "$n" "$f" "$RESET"
            passed=$((passed + 1))
        else
            printf '%sFAIL %s/%s %s %s\n' "$RED" "$g" "$n" "$f" "$RESET"
            printf '  Assert: %s\n' "$(format_assert "$a" "$e")"
            printf '  Output:\n---\n%s\n---\n' "$out"
            failed=$((failed + 1))
        fi
    done

    printf '\nTotal: %d | Passed: %d | Failed: %d\n' "$total" "$passed" "$failed"
    [[ $failed -eq 0 ]]
}

main "$@"
exit $?
