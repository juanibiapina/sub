#!/usr/bin/env bats

load test_helper

@test "slash comments: lists summary" {
  fixture "slash-comments"

  run main --commands

  assert_success
  assert_line "clone"
}

@test "slash comments: displays help" {
  fixture "slash-comments"

  run main --help clone

  assert_success
  assert_output "Clones a project locally

Usage: main clone [OPTIONS] <url>

Arguments:
  <url>  Repository URL

Options:
      --depth <DEPTH>  History depth
  -h, --help           Print help

Clones the repository at the given URL.

Extended documentation here."
}

@test "slash comments: validates arguments" {
  fixture "slash-comments"

  run main clone

  assert_failure
  assert_output --partial "the following required arguments were not provided:
  <url>"
}

@test "slash comments: parses arguments" {
  fixture "slash-comments"

  run main clone --depth=1 https://example.com/repo

  assert_success
  assert_output "--depth=1 https://example.com/repo
'url' 'https://example.com/repo' 'depth' '1'"
}

@test "slash comments: reports an invalid usage string" {
  fixture "slash-comments"

  run main --usage invalid-usage

  assert_failure
  assert_output --partial "main: invalid usage string"
}

@test "slash comments: literal command completions" {
  fixture "slash-comments"

  run main --completions clone

  assert_success
  assert_output "https://example.com/repo"
}

@test "slash comments: script completions" {
  fixture "slash-comments"

  run main --completions complete

  assert_success
  assert_output "Alice
Bob"
}

@test "slash comments: old completion system" {
  fixture "slash-comments"

  run main --completions old-complete

  assert_success
  assert_output "comp1
comp2"
}
