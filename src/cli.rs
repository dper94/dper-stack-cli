//! Convierte los argumentos en una orden válida, sin acceder a la red ni al disco.

use std::collections::BTreeSet;
use std::ffi::OsString;

use lexopt::{Arg, Parser};

use crate::project::{Tool, ToolSet};

pub enum Command {
    Menu,
    Help,
    Version,
    List,
    Update,
    UpdateSkills(SkillsRequest),
    Install(InstallRequest),
    Remove(SkillsRequest),
}

/// Orden sobre skills ya instaladas.
pub struct SkillsRequest {
    pub skills: SkillSelection,
    pub without_asking: bool,
}

pub struct InstallRequest {
    pub skills: SkillSelection,
    pub tools: ToolSet,
    pub replace_without_asking: bool,
}

/// `Named` nunca está vacío.
pub enum SkillSelection {
    All,
    Named(BTreeSet<String>),
}

pub enum UsageError {
    UnknownCommand(String),
    UnknownOption(String),
    UnexpectedArgument(String),
    UnexpectedValue(String),
    MissingSelection,
    NamesWithAll,
    MissingSkillsOption,
    MissingTools,
    UnknownTools(Vec<String>),
}

pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, UsageError> {
    let mut parser = Parser::from_args(args);
    let command = match next(&mut parser)? {
        None => return Ok(Command::Menu),
        Some(arg) if is_help(&arg) => return Ok(Command::Help),
        Some(Arg::Long("version") | Arg::Short('V')) => return Ok(Command::Version),
        Some(Arg::Value(name)) => name.to_string_lossy().into_owned(),
        Some(option) => return Err(unknown_option(&option)),
    };
    match command.as_str() {
        "list" => parse_without_arguments(&mut parser, Command::List),
        "update" => parse_update(&mut parser),
        "install" => parse_install(&mut parser),
        "remove" => parse_remove(&mut parser),
        _ => Err(UsageError::UnknownCommand(command)),
    }
}

fn parse_without_arguments(parser: &mut Parser, command: Command) -> Result<Command, UsageError> {
    match next(parser)? {
        None => Ok(command),
        Some(arg) if is_help(&arg) => Ok(Command::Help),
        Some(Arg::Value(value)) => Err(UsageError::UnexpectedArgument(
            value.to_string_lossy().into_owned(),
        )),
        Some(option) => Err(unknown_option(&option)),
    }
}

fn parse_update(parser: &mut Parser) -> Result<Command, UsageError> {
    let mut only_skills = false;
    let mut without_asking = false;
    let mut names = BTreeSet::new();
    while let Some(arg) = next(parser)? {
        match arg {
            Arg::Long("skills") => only_skills = true,
            Arg::Long("yes") => without_asking = true,
            Arg::Value(name) => {
                names.insert(name.to_string_lossy().into_owned());
            }
            arg if is_help(&arg) => return Ok(Command::Help),
            option => return Err(unknown_option(&option)),
        }
    }
    if !only_skills {
        return if without_asking || !names.is_empty() {
            Err(UsageError::MissingSkillsOption)
        } else {
            Ok(Command::Update)
        };
    }
    let skills = if names.is_empty() {
        SkillSelection::All
    } else {
        SkillSelection::Named(names)
    };
    Ok(Command::UpdateSkills(SkillsRequest {
        skills,
        without_asking,
    }))
}

fn parse_remove(parser: &mut Parser) -> Result<Command, UsageError> {
    let mut all = false;
    let mut without_asking = false;
    let mut names = BTreeSet::new();
    while let Some(arg) = next(parser)? {
        match arg {
            Arg::Long("all") => all = true,
            Arg::Long("yes") => without_asking = true,
            Arg::Value(name) => {
                names.insert(name.to_string_lossy().into_owned());
            }
            arg if is_help(&arg) => return Ok(Command::Help),
            option => return Err(unknown_option(&option)),
        }
    }
    Ok(Command::Remove(SkillsRequest {
        skills: explicit_selection(all, names)?,
        without_asking,
    }))
}

fn parse_install(parser: &mut Parser) -> Result<Command, UsageError> {
    let mut all = false;
    let mut names = BTreeSet::new();
    let mut tools: Option<String> = None;
    let mut replace_without_asking = false;

    while let Some(arg) = next(parser)? {
        match arg {
            Arg::Long("all") => all = true,
            Arg::Long("yes") => replace_without_asking = true,
            Arg::Long("tools") => {
                let value = parser.value().map_err(|_| UsageError::MissingTools)?;
                let list = tools.get_or_insert_default();
                list.push(',');
                list.push_str(&value.to_string_lossy());
            }
            Arg::Value(name) => {
                names.insert(name.to_string_lossy().into_owned());
            }
            arg if is_help(&arg) => return Ok(Command::Help),
            option => return Err(unknown_option(&option)),
        }
    }

    let skills = explicit_selection(all, names)?;
    let tools = match tools {
        None => ToolSet::all(),
        Some(list) => parse_tools(&list)?,
    };
    Ok(Command::Install(InstallRequest {
        skills,
        tools,
        replace_without_asking,
    }))
}

/// Exige elegir entre `--all` y una lista de nombres.
fn explicit_selection(all: bool, names: BTreeSet<String>) -> Result<SkillSelection, UsageError> {
    match (all, names.is_empty()) {
        (true, true) => Ok(SkillSelection::All),
        (false, false) => Ok(SkillSelection::Named(names)),
        (false, true) => Err(UsageError::MissingSelection),
        (true, false) => Err(UsageError::NamesWithAll),
    }
}

fn parse_tools(list: &str) -> Result<ToolSet, UsageError> {
    let mut tools = Vec::new();
    let mut unknown = Vec::new();
    for id in list.split(',').map(str::trim).filter(|id| !id.is_empty()) {
        match Tool::from_id(id) {
            Some(tool) => tools.push(tool),
            None => unknown.push(id.to_owned()),
        }
    }
    if !unknown.is_empty() {
        return Err(UsageError::UnknownTools(unknown));
    }
    ToolSet::new(tools).ok_or(UsageError::MissingTools)
}

fn next(parser: &mut Parser) -> Result<Option<Arg<'_>>, UsageError> {
    // `next` solo falla cuando la opción anterior traía un valor que no admite.
    parser.next().map_err(|error| match error {
        lexopt::Error::UnexpectedValue { option, .. } => UsageError::UnexpectedValue(option),
        other => UsageError::UnexpectedArgument(other.to_string()),
    })
}

fn is_help(arg: &Arg<'_>) -> bool {
    matches!(arg, Arg::Long("help") | Arg::Short('h'))
}

fn unknown_option(arg: &Arg<'_>) -> UsageError {
    UsageError::UnknownOption(match arg {
        Arg::Short(letter) => format!("-{letter}"),
        Arg::Long(name) => format!("--{name}"),
        Arg::Value(value) => value.to_string_lossy().into_owned(),
    })
}
