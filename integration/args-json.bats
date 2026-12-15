#!/usr/bin/env bats
load test_helper

PROJECT_DIR="$SUB_TEST_DIR/project"

@test "args json: flags are true, options are strings, positionals keep rest values apart" {
  fixture "project"

  run $SUB_BIN --name main --absolute "$PROJECT_DIR" -- env-args-json -u --long --value=thing pos ex1 ex2 --more

  assert_success
  assert_output '{"positionals":["pos","ex1","ex2","--more"],"values":{"long":true,"u":true,"value":"thing"}}'
}

@test "args json: flags and optional arguments that were not passed are omitted" {
  fixture "project"

  run $SUB_BIN --name main --absolute "$PROJECT_DIR" -- env-args-json --value=thing pos

  assert_success
  assert_output '{"positionals":["pos"],"values":{"value":"thing"}}'
}

@test "args json: a command without a usage comment gets every argument as a positional" {
  fixture "project"

  run $SUB_BIN --name main --absolute "$PROJECT_DIR" -- no-doc-args-json 'a b' --c

  assert_success
  assert_output '{"positionals":["a b","--c"],"values":{}}'
}

@test "args json: values round trip through JSON.parse unchanged" {
  fixture "slash-comments"

  title='say "hi" it'"'"'s a \\ path'
  first='x"$(touch '"$SUB_TEST_DIR"'/PWNED)"y'
  second=$'line one\nline two ñ €'

  run main args-json Juan --title="$title" "$first" "$second"

  assert_success
  assert_output "$title
Juan
$first
$second"
  refute [ -e "$SUB_TEST_DIR/PWNED" ]
}
