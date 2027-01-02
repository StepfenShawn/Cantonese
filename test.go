package main

import (
	"bytes"
	"fmt"
	"os"
	"os/exec"
	"strings"
)

const (
	green = "\033[32m"
	red   = "\033[31m"
	reset = "\033[0m"
)

type Case struct {
	Group    string
	Name     string
	File     string
	Assert   string // "eq" | "contains" | "no_contains_and_non_empty"
	Expected string
}

var cases = []Case{
	// ========== BasicTest ==========
	{"BasicTest", "test_hello_world", "examples/basic/HelloWorld.cantonese", "eq", "Hello World!\n"},
	{"BasicTest", "test_assign", "examples/basic/assign.cantonese", "eq", "1\n3\n"},
	{"BasicTest", "test_comment", "examples/basic/comment.cantonese", "eq", "Run OK\n"},
	{"BasicTest", "test_assert", "examples/basic/assert.cantonese", "contains", "AssertionError"},
	{"BasicTest", "test_class", "examples/basic/class.cantonese", "eq", "Duck is swimming\nDuck is sleeping\n公\n"},
	{"BasicTest", "test_callpython", "examples/basic/call_python.cantonese", "eq", "10\n"},
	{"BasicTest", "test_exit", "examples/basic/exit.cantonese", "eq", "执行exit\n"},
	{"BasicTest", "test_for", "examples/basic/for.cantonese", "eq", "1\n2\n3\n4\n1\n2\n3\n"},
	{"BasicTest", "test_function", "examples/basic/function.cantonese", "eq", "Hello\nHello World1\n"},
	{"BasicTest", "test_if", "examples/basic/if.cantonese", "eq", "A 係 3\nB 係 1\n"},
	{"BasicTest", "test_import", "examples/basic/import.cantonese", "eq", "1\n3\n5.0\n1\n测试成功\n"},
	{"BasicTest", "test_lambda", "examples/basic/lambda.cantonese", "eq", "4\n"},
	{"BasicTest", "test_list", "examples/basic/list.cantonese", "eq", "[2, 3, 3]\n3\n2\n3\n3\n[]\n"},
	{"BasicTest", "test_match", "examples/basic/match.cantonese", "eq", "Not found\n"},
	{"BasicTest", "test_raise", "examples/basic/raise.cantonese", "contains", "ImportError"},
	{"BasicTest", "test_set", "examples/basic/set.cantonese", "no_contains_and_non_empty", "濑嘢"},
	{"BasicTest", "test_try_finally", "examples/basic/try_finally.cantonese", "eq", "揾到NameError\n执手尾: \n1 1\n"},
	{"BasicTest", "test_type", "examples/basic/type.cantonese", "eq", "<class 'int'>\n<class 'cantonese_rs.libs.std.Str'>\n"},
	{"BasicTest", "test_while", "examples/basic/while.cantonese", "eq", "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n"},

	// ========== AlgoTest ==========
	{"AlgoTest", "test_binary_search", "examples/algorithms/binary_search.cantonese", "eq", "揾到啦!!!\n揾唔到: (\n"},
	{"AlgoTest", "test_bubble_sort", "examples/algorithms/bubble_sort.cantonese", "eq", "[11, 12, 22, 25, 34, 64, 90]\n[12, 21, 22, 55, 77, 90, 97]\n"},
	{"AlgoTest", "test_fib", "examples/algorithms/fib.cantonese", "eq", "55\n1\n"},
	{"AlgoTest", "test_factorial", "examples/algorithms/factorial.cantonese", "eq", "2\n720\n"},
	{"AlgoTest", "test_fizzbuzz", "examples/algorithms/fizzbuzz.cantonese", "no_contains_and_non_empty", "濑嘢"},
	{"AlgoTest", "test_insert_sort", "examples/algorithms/insert_sort.cantonese", "eq", "[11, 12, 22, 25, 34, 64, 90]\n[12, 21, 22, 55, 77, 90, 97]\n"},
	{"AlgoTest", "test_linear_search", "examples/algorithms/linear_search.cantonese", "eq", "揾到啦:)\n揾唔到:(\n"},
	{"AlgoTest", "test_max", "examples/algorithms/max.cantonese", "eq", "34\n27\n"},
	{"AlgoTest", "test_Tower_of_Hanoi", "examples/algorithms/Tower_of_Hanoi.cantonese", "no_contains_and_non_empty", "濑嘢"},
	{"AlgoTest", "test_climbStairs", "examples/leetcode/climbStairs.cantonese", "no_contains_and_non_empty", "濑嘢"},
	{"AlgoTest", "test_getSum", "examples/leetcode/getSum.cantonese", "no_contains_and_non_empty", "濑嘢"},
	{"AlgoTest", "test_numIdenticalPairs", "examples/leetcode/numIdenticalPairs.cantonese", "no_contains_and_non_empty", "濑嘢"},
	{"AlgoTest", "test_rotateString", "examples/leetcode/rotateString.cantonese", "no_contains_and_non_empty", "濑嘢"},
	{"AlgoTest", "test_singleNumber", "examples/leetcode/singleNumber.cantonese", "no_contains_and_non_empty", "濑嘢"},

	// ========== MiscTest ==========
	{"MiscTest", "test_calc_corr", "examples/numerical/calc_corr.cantonese", "eq", "0.8066499427138474\n"},
	{"MiscTest", "test_Matrix", "examples/numerical/Matrix.cantonese", "eq", "Matrix: [[1, 1], [2, 2]]\nMatrix: [[2, 2], [3, 3]]\nMatrix: [[3, 3], [5, 5]]\nMatrix: [[3, 3, 3], [6, 6, 6]]\n"},
	{"MiscTest", "test_knn", "examples/machine_learning/KNN.cantonese", "eq", "动作片\n"},
	{"MiscTest", "test_linear_regression", "examples/machine_learning/linear_regression.cantonese", "eq", "Linear function is:\ny=0.530960991635149x+189.75347155122432\n667.6183640228585\n"},

	// ========== LibTest ==========
	{"LibTest", "test_csv_parse", "examples/lib_sample/csv_parse.cantonese", "eq",
		"['id', 'name', ' age', 'gender', 'class_num']\n" +
			"['1001', '张三', '18', 'male', '01']\n" +
			"['1002', '李四', '19', 'male', '01']\n" +
			"['1003', '王五', '19', 'famale', '01']\n" +
			"['1004', '李华', '18', 'male', '01']\n"},
	{"LibTest", "test_file", "examples/lib_sample/file.cantonese", "no_contains_and_non_empty", "濑嘢!"},
	{"LibTest", "test_random", "examples/lib_sample/random.cantonese", "no_contains_and_non_empty", "濑嘢!"},
	{"LibTest", "test_re", "examples/lib_sample/re.cantonese", "eq", "(0, 3)\nNone\n"},
}

func runExample(path string) string {
	var stdout, stderr bytes.Buffer
	cmd := exec.Command("python", "-m", "cantonese_rs.cantonese", path)
	cmd.Env = append(os.Environ(), "PYTHONIOENCODING=utf-8", "PYTHONUTF8=1")
	cmd.Stdout = &stdout
	cmd.Stderr = &stderr
	_ = cmd.Run()

	combined := stdout.String() + stderr.String()

	return filterWarnings(combined)
}

func filterWarnings(s string) string {
	lines := strings.Split(s, "\n")
	out := make([]string, 0, len(lines))
	skip := false
	for _, line := range lines {
		line = strings.TrimSuffix(line, "\r") // sed 's/\r$//'
		if strings.Contains(line, "found in sys.modules after import of package") {
			skip = true
			continue
		}
		if skip && strings.Contains(line, "warn(RuntimeWarning(msg))") {
			skip = false
			continue
		}
		skip = false
		out = append(out, line)
	}
	return strings.Join(out, "\n")
}

func checkAssert(out, atype, exp string) bool {
	switch atype {
	case "eq":
		return out == exp
	case "contains":
		return strings.Contains(out, exp)
	case "no_contains_and_non_empty":
		return !strings.Contains(out, exp) && out != ""
	default:
		return false
	}
}

func formatAssert(atype, exp string) string {
	switch atype {
	case "eq":
		return fmt.Sprintf("expect == %q", exp)
	case "contains":
		return fmt.Sprintf("expect contains %q", exp)
	case "no_contains_and_non_empty":
		return fmt.Sprintf("expect not contains %q and non-empty", exp)
	}
	return ""
}

func main() {
	fmt.Println("OK sir! Ready to test!!!")

	passed, failed := 0, 0
	for _, c := range cases {
		out := runExample(c.File)

		if checkAssert(out, c.Assert, c.Expected) {
			fmt.Printf("%sPASS %s/%s %s %s\n", green, c.Group, c.Name, c.File, reset)
			passed++
		} else {
			fmt.Printf("%sFAIL %s/%s %s %s\n", red, c.Group, c.Name, c.File, reset)
			fmt.Printf("  Assert: %s\n", formatAssert(c.Assert, c.Expected))
			fmt.Printf("  Output:\n---\n%s\n---\n", out)
			failed++
		}
	}

	fmt.Printf("\nTotal: %d | Passed: %d | Failed: %d\n", len(cases), passed, failed)
	if failed != 0 {
		os.Exit(1)
	}
}
