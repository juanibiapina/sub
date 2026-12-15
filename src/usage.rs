extern crate clap;

use chumsky::prelude::*;
use clap::{Command, Arg};
use clap::error::{ContextKind, ContextValue};
use clap::parser::ValueSource;

use std::path::Path;
use std::collections::HashMap;

use crate::parser;
use crate::error::{Error, Result};
use crate::config::Config;

#[derive(Debug, PartialEq)]
pub enum ArgBase {
    Positional(String),
    Short(char),
    Long(String, Option<String>),
}

#[derive(Debug, PartialEq)]
pub struct ArgSpec {
    base: ArgBase,
    required: bool,
    exclusive: bool,
}

#[derive(Debug, PartialEq)]
struct UsageLang {
    arguments: Vec<ArgSpec>,
    rest: Option<String>,
}

#[derive(Debug, PartialEq, Clone)]
pub enum CompletionType {
    Script,
    LiteralCommand(String),
}

#[derive(Debug, PartialEq)]
struct OptionSpec {
    name: String,
    completion_type: Option<CompletionType>,
    description: Option<String>,
}

fn option_parser() -> impl Parser<char, OptionSpec, Error = Simple<char>> {
    let ident = filter(|c: &char| c.is_ascii_alphabetic())
        .chain(filter(|c: &char| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').repeated())
        .collect();

    let completion_type_script = just("script").map(|_| CompletionType::Script);
    let completion_type_literal_command = just('`').ignore_then(take_until(just('`')).padded()).map(|(s, _)| CompletionType::LiteralCommand(s.into_iter().collect()));

    let completion_type = completion_type_script.or(completion_type_literal_command);

    let description = take_until(end()).padded().map(|(s, _)| s.into_iter().collect());

    ident.padded().then(completion_type.delimited_by(just('('), just(')')).or_not()).then_ignore(just(':')).then(description.padded()).map(|((name, completion_type), description)| OptionSpec {
        name,
        completion_type,
        description: Some(description),
    })
}

fn usage_parser() -> impl Parser<char, UsageLang, Error = Simple<char>> {
    let prefix = just("Usage:").padded();

    let cmd_token = just("{cmd}").padded();

    let ident = filter(|c: &char| c.is_ascii_alphabetic())
        .chain(filter(|c: &char| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').repeated())
        .collect();
    let value = filter(|c: &char| c.is_ascii_alphabetic() && c.is_uppercase()).repeated().at_least(1).map(|v| v.into_iter().collect::<String>());

    let short = just("-").ignore_then(filter(|c: &char| c.is_alphabetic())).padded().map(ArgBase::Short);
    let long = just("--").ignore_then(ident).then(just('=').ignore_then(value).or_not()).padded().map(|(k, v)| ArgBase::Long(k, v));

    let optional_positional = ident.padded().map(ArgBase::Positional);
    let required_positional = just('<').ignore_then(ident).then_ignore(just('>')).padded().map(ArgBase::Positional);

    let in_optional = short.or(long).or(optional_positional);
    let in_required = short.or(long).or(required_positional);

    let optional = just('[').ignore_then(in_optional).then_ignore(just(']')).then(just('!').or_not().map(|e| e.is_some())).padded().map(|(s, e)| ArgSpec { base: s, required: false, exclusive: e });
    let required = in_required.padded().map(|s| ArgSpec { base: s, required: true, exclusive: false });

    let argument = optional.or(required).then_ignore(none_of(".").ignored().or(end()).rewind());

    let rest = just('[').ignore_then(ident).then_ignore(just("]...")).padded();

    prefix.ignore_then(cmd_token).ignore_then(argument.repeated()).then(rest.or_not()).then_ignore(end()).map(|(args, rest)| {
        UsageLang {
            arguments: args,
            rest,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_without_rest() {
        let input = " Usage: {cmd} <name> <m2-_m> -f --long [opt] [-o] [--longopt] [--value=VALUE] [--exclusive=EXCLUSIVE]!";
        let result = usage_parser().parse(input).unwrap();
        assert_eq!(result, UsageLang {
            arguments: vec![
                ArgSpec{ base: ArgBase::Positional("name".to_owned()), required: true, exclusive: false },
                ArgSpec{ base: ArgBase::Positional("m2-_m".to_owned()), required: true, exclusive: false },
                ArgSpec{ base: ArgBase::Short('f'), required: true, exclusive: false },
                ArgSpec{ base: ArgBase::Long("long".to_owned(), None), required: true, exclusive: false },
                ArgSpec{ base: ArgBase::Positional("opt".to_owned()), required: false, exclusive: false },
                ArgSpec{ base: ArgBase::Short('o'), required: false, exclusive: false },
                ArgSpec{ base: ArgBase::Long("longopt".to_owned(), None), required: false, exclusive: false },
                ArgSpec{ base: ArgBase::Long("value".to_owned(), Some("VALUE".to_owned())), required: false, exclusive: false },
                ArgSpec{ base: ArgBase::Long("exclusive".to_owned(), Some("EXCLUSIVE".to_owned())), required: false, exclusive: true },
            ],
            rest: None,
        });
    }

    #[test]
    fn parse_with_rest() {
        let input = " Usage: {cmd} <name> [opt] [rest]...";
        let result = usage_parser().parse(input).unwrap();
        assert_eq!(result, UsageLang {
            arguments: vec![
                ArgSpec{ base: ArgBase::Positional("name".to_owned()), required: true, exclusive: false },
                ArgSpec{ base: ArgBase::Positional("opt".to_owned()), required: false, exclusive: false },
            ],
            rest: Some("rest".to_owned()),
        });
    }

    #[test]
    fn shell_quote_wraps_values_in_single_quotes() {
        assert_eq!(shell_quote(""), "''");
        assert_eq!(shell_quote("plain"), "'plain'");
        assert_eq!(shell_quote("with space"), "'with space'");
    }

    #[test]
    fn shell_quote_escapes_single_quotes() {
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
        assert_eq!(shell_quote("'"), r"''\'''");
    }

    #[test]
    fn shell_quote_leaves_other_metacharacters_untouched() {
        assert_eq!(shell_quote("a\"b"), "'a\"b'");
        assert_eq!(shell_quote("$HOME ${x} $(id)"), "'$HOME ${x} $(id)'");
        assert_eq!(shell_quote("`id`"), "'`id`'");
        assert_eq!(shell_quote(r"a\b"), r"'a\b'");
        assert_eq!(shell_quote("a\nb"), "'a\nb'");
        assert_eq!(shell_quote("*"), "'*'");
        assert_eq!(shell_quote("-x"), "'-x'");
        assert_eq!(shell_quote("[k]=v"), "'[k]=v'");
    }
}

/// Quotes a string so that a shell re-parsing it (as bash does for
/// `declare -A args="($_NAME_ARGS)"`) recovers the original bytes exactly,
/// with no expansion, substitution, splitting or globbing.
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

pub struct ParsedArgs {
    pub kv: String,
    pub json: String,
}

pub struct Usage {
    command: Command,
    completions: HashMap<String, CompletionType>,
    error: Option<Error>,
}

impl Usage {
    pub fn new(command: Command, completions: HashMap<String, CompletionType>, error: Option<Error>) -> Self {
        Self {
            command,
            completions,
            error,
        }
    }

    pub fn generate(&self) -> String {
        self.command.clone().render_usage().ansi().to_string()
    }

    pub fn validate(&self) -> Result<()> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }

        Ok(())
    }

    pub fn summary(&self) -> String {
        self.command.get_about().map(|s| s.ansi().to_string()).unwrap_or_default()
    }

    pub fn help(&self) -> Result<String> {
        self.validate()?;

        Ok(self.command.clone().render_help().ansi().to_string())
    }

    pub fn provides_completions(&self) -> bool {
        !self.completions.is_empty()
    }

    pub fn get_completion_type(&self, name: &str) -> Option<CompletionType> {
        self.completions.get(name).cloned()
    }

    pub fn get_next_option_name_for_completions(&self, args: &Vec<String>) -> Option<String> {
        let clap_args = self.command.clone().try_get_matches_from(args);

        let name = match clap_args {
            Ok(_) => None,
            Err(e) => {
                let mut result = None;

                for (k, v) in e.context() {
                    if k == ContextKind::InvalidArg {
                        if let ContextValue::Strings(args) = v {
                            for arg in args {
                                // look for first positional argument that's missing
                                if arg.starts_with("<") && arg.ends_with(">") {
                                    result = Some(arg.trim_matches(|c| c == '<' || c == '>').to_owned());
                                    break;
                                }
                            }
                        }
                    }
                }

                result
            }
        };

        name
    }

    pub fn parse_args(&self, args: &Vec<String>) -> Result<ParsedArgs> {
        let clap_args = self.command.clone().get_matches_from(args);

        let mut args_parts = Vec::<String>::new();
        let mut positionals = Vec::<serde_json::Value>::new();
        let mut values = serde_json::Map::new();

        for arg in self.command.get_arguments() {
            let id = arg.get_id().as_str();

            if let Some(raw_values) = clap_args.get_raw(id) {
                let mut value_parts = Vec::new();

                for v in raw_values {
                    value_parts.push(v.to_str().ok_or(Error::InvalidUTF8)?.to_string());
                }

                args_parts.push(shell_quote(id));
                args_parts.push(shell_quote(&value_parts.join(" ")));

                if arg.is_positional() {
                    positionals.extend(value_parts.into_iter().map(serde_json::Value::String));
                } else if arg.get_num_args().is_some_and(|n| !n.takes_values()) {
                    if clap_args.value_source(id) == Some(ValueSource::CommandLine) {
                        values.insert(id.to_owned(), serde_json::Value::Bool(true));
                    }
                } else if let Some(value) = value_parts.into_iter().next() {
                    values.insert(id.to_owned(), serde_json::Value::String(value));
                }
            }
        }

        let json = serde_json::json!({ "values": values, "positionals": positionals }).to_string();

        Ok(ParsedArgs {
            kv: args_parts.join(" "),
            json,
        })
    }
}

pub fn extract_usage(config: &Config, path: &Path, cmd: &str) -> Usage {
    let docs = parser::extract_docs(path);

    let mut command = config.base_command(cmd).no_binary_name(true);

    if let Some(summary) = docs.summary {
        command = command.about(summary);
    }

    if let Some(description) = docs.description {
        command = command.after_help(description);
    }

    // TODO: make this a vec of errors
    let mut error = None;

    let mut options = HashMap::<String, OptionSpec>::new();

    for line in docs.options {
        match option_parser().parse(line) {
            Ok(option) => {
                options.insert(option.name.clone(), option);
            },
            Err(e) => error = Some(Error::InvalidOptionString(e)),
        }
    }

    if let Some(line) = docs.usage {
        match usage_parser().parse(line) {
            Ok(usage_lang) => {
                command = apply_arguments(command, usage_lang, &options);
            },
            Err(e) => error = Some(Error::InvalidUsageString(e)),
        }
    } else {
        command = command.arg(Arg::new("args").help("other arguments").trailing_var_arg(true).num_args(..).allow_hyphen_values(true));
    }

    let completions: HashMap<String, CompletionType> = options.iter().filter_map(|(name, spec)| {
        spec.completion_type.as_ref().map(|completion_type| (name.clone(), completion_type.clone()))
    }).collect();

    // both command and error are returned because an invalid usage string doesn't prevent the
    // command from being invoked, but it should be reported to the user
    Usage::new(command, completions, error)
}

fn apply_arguments(mut command: Command, usage_lang: UsageLang, options: &HashMap<String, OptionSpec>) -> Command {
    for arg in usage_lang.arguments {
        let mut clap_arg = match arg.base {
            ArgBase::Positional(ref name) => {
                Arg::new(name).required(true)
            }
            ArgBase::Short(character) => {
                Arg::new(character.to_string()).short(character).num_args(0).required(true)
            }
            ArgBase::Long(ref name, value) => {
                let mut arg = Arg::new(name).long(name).required(true);
                if let Some(value) = value {
                    arg = arg.num_args(1).value_name(value);
                } else {
                    arg = arg.num_args(0);
                }
                arg
            }
        };

        clap_arg = clap_arg.exclusive(arg.exclusive);
        clap_arg = clap_arg.required(arg.required);

        if let Some(option) = options.get(clap_arg.get_id().as_str()) {
            if let Some(description) = &option.description {
                clap_arg = clap_arg.help(description);
            }
        }

        command = command.arg(clap_arg);
    }

    if let Some(rest) = usage_lang.rest {
        command = command.arg(Arg::new(rest).trailing_var_arg(true).num_args(..).allow_hyphen_values(true));
    }

    command
}
