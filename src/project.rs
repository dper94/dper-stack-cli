//! Localiza el proyecto y calcula qué cambiaría, sin modificarlo.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::origin::{Skill, SkillFile};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tool {
    Claude,
    Codex,
    Antigravity,
    OpenCode,
}

impl Tool {
    pub const ALL: [Tool; 4] = [Tool::Claude, Tool::Codex, Tool::Antigravity, Tool::OpenCode];

    pub fn id(self) -> &'static str {
        match self {
            Tool::Claude => "claude",
            Tool::Codex => "codex",
            Tool::Antigravity => "antigravity",
            Tool::OpenCode => "opencode",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.id() == id)
    }

    pub fn destination(self) -> Destination {
        match self {
            Tool::Claude => Destination::Claude,
            Tool::Codex | Tool::Antigravity | Tool::OpenCode => Destination::Agents,
        }
    }
}

/// Herramientas elegidas. Nunca está vacío.
pub struct ToolSet(BTreeSet<Tool>);

impl ToolSet {
    pub fn new(tools: impl IntoIterator<Item = Tool>) -> Option<Self> {
        let tools: BTreeSet<Tool> = tools.into_iter().collect();
        (!tools.is_empty()).then_some(Self(tools))
    }

    pub fn all() -> Self {
        Self(Tool::ALL.into())
    }

    fn destinations(&self) -> BTreeSet<Destination> {
        self.0.iter().map(|tool| tool.destination()).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Destination {
    Claude,
    Agents,
}

impl Destination {
    /// Carpeta de la herramienta, relativa al proyecto.
    pub fn base(self) -> &'static str {
        match self {
            Destination::Claude => ".claude",
            Destination::Agents => ".agents",
        }
    }

    /// Carpeta de skills, relativa al proyecto.
    pub fn skills_folder(self) -> &'static str {
        match self {
            Destination::Claude => ".claude/skills",
            Destination::Agents => ".agents/skills",
        }
    }
}

pub struct ProjectRoot(PathBuf);

impl ProjectRoot {
    /// Raíz del repositorio git que contiene `from` o, si no hay ninguno, `from`.
    pub fn discover(from: &Path) -> Self {
        // En los worktrees y submódulos `.git` es un archivo.
        let root = from.ancestors().find(|folder| folder.join(".git").exists());
        Self(root.unwrap_or(from).to_owned())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Create,
    Replace,
    KeepIdentical,
    SkipRejected,
}

pub struct Step<'a> {
    pub skill: &'a Skill,
    pub destination: Destination,
    pub action: Action,
}

/// Un paso por cada skill y carpeta de destino, agrupados por carpeta.
pub struct Plan<'a> {
    steps: Vec<Step<'a>>,
}

pub enum ProjectError {
    UnsafePath { path: PathBuf },
    Unreadable { path: PathBuf, source: io::Error },
}

impl<'a> Plan<'a> {
    pub fn build(
        root: &ProjectRoot,
        skills: &[&'a Skill],
        tools: &ToolSet,
    ) -> Result<Self, ProjectError> {
        let mut steps = Vec::new();
        for destination in tools.destinations() {
            let skills_folder = root.path().join(destination.skills_folder());
            let reachable = is_real_folder(&root.path().join(destination.base()))?
                && is_real_folder(&skills_folder)?;
            for &skill in skills {
                let installed = skills_folder.join(skill.name.as_str());
                let action = if !reachable || !is_real_folder(&installed)? {
                    Action::Create
                } else if is_identical(skill, &installed)? {
                    Action::KeepIdentical
                } else {
                    Action::Replace
                };
                steps.push(Step {
                    skill,
                    destination,
                    action,
                });
            }
        }
        Ok(Self { steps })
    }

    pub fn steps(&self) -> &[Step<'a>] {
        &self.steps
    }

    pub fn conflicts(&self) -> impl Iterator<Item = &Step<'a>> {
        self.steps
            .iter()
            .filter(|step| step.action == Action::Replace)
    }

    pub fn reject_conflicts(mut self) -> Self {
        for step in &mut self.steps {
            if step.action == Action::Replace {
                step.action = Action::SkipRejected;
            }
        }
        self
    }
}

/// `false` si no existe. Un enlace o un archivo en su lugar es un error.
fn is_real_folder(path: &Path) -> Result<bool, ProjectError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(true),
        Ok(_) => Err(ProjectError::UnsafePath {
            path: path.to_owned(),
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(unreadable(path, error)),
    }
}

fn is_identical(skill: &Skill, installed: &Path) -> Result<bool, ProjectError> {
    let mut matching = 0;
    let mut pending = vec![PathBuf::new()];
    while let Some(folder) = pending.pop() {
        let folder_path = installed.join(&folder);
        for entry in fs::read_dir(&folder_path).map_err(|e| unreadable(&folder_path, e))? {
            let entry = entry.map_err(|e| unreadable(&folder_path, e))?;
            let path = entry.path();
            let kind = entry.file_type().map_err(|e| unreadable(&path, e))?;
            let relative = folder.join(entry.file_name());
            if kind.is_dir() {
                pending.push(relative);
                continue;
            }
            let Some(expected) = skill.files.get(&relative).filter(|_| kind.is_file()) else {
                return Ok(false);
            };
            if !has_contents(&path, expected)? {
                return Ok(false);
            }
            matching += 1;
        }
    }
    Ok(matching == skill.files.len())
}

fn has_contents(path: &Path, expected: &SkillFile) -> Result<bool, ProjectError> {
    let contents = fs::read(path).map_err(|e| unreadable(path, e))?;
    Ok(contents == expected.contents)
}

fn unreadable(path: &Path, source: io::Error) -> ProjectError {
    ProjectError::Unreadable {
        path: path.to_owned(),
        source,
    }
}
