extern crate regex;

use regex::Regex;

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

const COMMENT_MARKERS: [&str; 2] = ["//", "#"];

fn extract_initial_comment_block(path: &Path) -> Vec<String> {
    let file = File::open(path).unwrap();

    let mut lines = BufReader::new(file).lines().map(|line| line.unwrap()).peekable();

    if lines.peek().is_some_and(|line| line.starts_with("#!")) {
        lines.next();
    }

    let Some(marker) = lines.peek().and_then(|line| COMMENT_MARKERS.iter().find(|marker| line.starts_with(*marker))) else {
        return Vec::new();
    };

    lines.map_while(|line| line.strip_prefix(marker).map(str::to_owned)).collect()
}

#[derive(PartialEq)]
enum Mode {
    Out,
    Options,
    Description,
}

pub struct Docs {
    pub summary: Option<String>,
    pub usage: Option<String>,
    pub options: Vec<String>,
    pub description: Option<String>,
}

pub fn extract_docs(path: &Path) -> Docs {
    lazy_static! {
        static ref SUMMARY_RE: Regex = Regex::new(r"^ Summary: (.*)$").unwrap();
        static ref INDENTED_RE: Regex = Regex::new(r"^ ( .*)$").unwrap();
        static ref EXTENDED_RE: Regex = Regex::new(r"^ (.*)$").unwrap();
    }

    let comment_block = extract_initial_comment_block(path);

    let mut summary = None;
    let mut usage = None;
    let mut options = Vec::new();
    let mut description = Vec::new();

    let mut mode = Mode::Out;

    for line in comment_block.iter().map(String::as_str) {
        if mode == Mode::Out {
            if line.is_empty() {
                continue;
            }

            if let Some(caps) = SUMMARY_RE.captures(line) {
                if let Some(m) = caps.get(1) {
                    summary = Some(m.as_str().trim().to_owned());
                    continue;
                }
            }

            if line.starts_with(" Usage:") {
                usage = Some(line.to_owned());
                continue;
            }

            if line == " Options:" {
                mode = Mode::Options;
                continue;
            }

            if let Some(caps) = EXTENDED_RE.captures(line) {
                if let Some(m) = caps.get(1) {
                    description.push(m.as_str().trim().to_owned());
                    mode = Mode::Description;
                    continue;
                }
            }
        }

        if mode == Mode::Options {
            if line.is_empty() {
                mode = Mode::Out;
            }

            if let Some(caps) = INDENTED_RE.captures(line) {
                if let Some(m) = caps.get(1) {
                    options.push(m.as_str().trim().to_owned());
                    continue;
                }
            }
        }

        if mode == Mode::Description {
            if line.is_empty() {
                description.push("".to_owned());
                continue;
            }

            if let Some(caps) = EXTENDED_RE.captures(line) {
                if let Some(m) = caps.get(1) {
                    description.push(m.as_str().trim().to_owned());
                    continue;
                }
            }
        }
    }

    Docs {
        summary,
        usage,
        options,
        description: if description.is_empty() { None } else { Some(description.join("\n")) },
    }
}

pub fn provides_completions(path: &Path) -> bool {
    let file = File::open(path).unwrap();

    for line in BufReader::new(file).lines() {
        let line = line.unwrap();
        if COMMENT_MARKERS.iter().any(|marker| line.strip_prefix(marker) == Some(" Provide completions")) {
            return true;
        }
    }

    false
}
