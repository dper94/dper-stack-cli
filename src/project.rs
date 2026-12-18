//! Localiza el proyecto y calcula qué cambiaría, sin modificarlo.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::cli::SkillSelection;
use crate::origin::{Catalog, Skill, SkillFile, SkillName};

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
    const ALL: [Destination; 2] = [Destination::Claude, Destination::Agents];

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

    /// Si alguna carpeta de destino contiene alguna carpeta, sea o no una skill del origen.
    pub fn has_skill_folders(&self) -> bool {
        Destination::ALL.into_iter().any(|destination| {
            fs::read_dir(self.0.join(destination.skills_folder()))
                .is_ok_and(|entries| entries.flatten().any(|entry| entry.path().is_dir()))
        })
    }
}

/// Skill del origen y las carpetas de destino donde se puede actuar sobre ella.
pub struct SkillTarget<'a> {
    pub skill: &'a Skill,
    /// Nunca está vacío.
    destinations: Vec<Destination>,
}

/// Busca por nombre las skills del origen. No comprueba que cada una sea una carpeta normal: eso
/// solo importa para las que se vayan a cambiar.
pub fn find_installed<'a>(
    root: &ProjectRoot,
    catalog: &'a Catalog,
) -> Result<Vec<SkillTarget<'a>>, ProjectError> {
    let mut folders = Vec::new();
    for destination in Destination::ALL {
        if has_skills_folder(root, destination)? {
            folders.push((destination, root.path().join(destination.skills_folder())));
        }
    }
    let mut installed = Vec::new();
    for skill in catalog.skills() {
        let mut destinations = Vec::new();
        for (destination, folder) in &folders {
            let path = folder.join(skill.name.as_str());
            match fs::symlink_metadata(&path) {
                Ok(_) => destinations.push(*destination),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(unreadable(&path, error)),
            }
        }
        if !destinations.is_empty() {
            installed.push(SkillTarget {
                skill,
                destinations,
            });
        }
    }
    Ok(installed)
}

/// Añade las skills del origen que faltan en el proyecto, destinadas a las carpetas que ya tienen
/// alguna. Si no hay ninguna instalada, no añade nada: ese proyecto no usa las de `dper-stack`.
pub fn add_missing<'a>(
    mut installed: Vec<SkillTarget<'a>>,
    catalog: &'a Catalog,
) -> Vec<SkillTarget<'a>> {
    let in_use: BTreeSet<Destination> = installed
        .iter()
        .flat_map(|target| target.destinations.iter().copied())
        .collect();
    if in_use.is_empty() {
        return installed;
    }
    for skill in catalog.skills() {
        if !installed.iter().any(|i| i.skill.name == skill.name) {
            installed.push(SkillTarget {
                skill,
                destinations: in_use.iter().copied().collect(),
            });
        }
    }
    installed.sort_by(|a, b| a.skill.name.cmp(&b.skill.name));
    installed
}

pub struct NotInstalled {
    pub names: Vec<String>,
    pub installed: Vec<SkillName>,
}

pub fn select_installed<'a>(
    mut installed: Vec<SkillTarget<'a>>,
    selection: &SkillSelection,
) -> Result<Vec<SkillTarget<'a>>, NotInstalled> {
    let SkillSelection::Named(names) = selection else {
        return Ok(installed);
    };
    let missing: Vec<String> = names
        .iter()
        .filter(|name| !installed.iter().any(|i| i.skill.name.as_str() == *name))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return Err(NotInstalled {
            names: missing,
            installed: installed.iter().map(|i| i.skill.name.clone()).collect(),
        });
    }
    installed.retain(|i| names.contains(i.skill.name.as_str()));
    Ok(installed)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Create,
    Replace,
    KeepIdentical,
    SkipRejected,
    Remove {
        /// Si difiere del origen: borrarla podría perder cambios locales.
        differs: bool,
    },
}

/// Estado de una skill en una carpeta de destino respecto al origen.
enum Copy {
    Missing,
    Identical,
    Different,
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
            let reachable = has_skills_folder(root, destination)?;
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

    /// Crea las copias que faltan y reemplaza las distintas. Queda vacío si todas están al día.
    pub fn update(root: &ProjectRoot, installed: &[SkillTarget<'a>]) -> Result<Self, ProjectError> {
        Self::for_installed(root, installed, |copy| match copy {
            Copy::Missing => Some(Action::Create),
            Copy::Identical => None,
            Copy::Different => Some(Action::Replace),
        })
    }

    pub fn remove(root: &ProjectRoot, installed: &[SkillTarget<'a>]) -> Result<Self, ProjectError> {
        Self::for_installed(root, installed, |copy| match copy {
            Copy::Missing => None,
            Copy::Identical => Some(Action::Remove { differs: false }),
            Copy::Different => Some(Action::Remove { differs: true }),
        })
    }

    /// `choose` decide qué hacer con cada copia según cómo esté.
    fn for_installed(
        root: &ProjectRoot,
        installed: &[SkillTarget<'a>],
        choose: impl Fn(Copy) -> Option<Action>,
    ) -> Result<Self, ProjectError> {
        let mut steps = Vec::new();
        for destination in Destination::ALL {
            for SkillTarget {
                skill,
                destinations,
            } in installed
            {
                let path = root
                    .path()
                    .join(destination.skills_folder())
                    .join(skill.name.as_str());
                if !destinations.contains(&destination) {
                    continue;
                }
                let copy = if !is_real_folder(&path)? {
                    Copy::Missing
                } else if is_identical(skill, &path)? {
                    Copy::Identical
                } else {
                    Copy::Different
                };
                if let Some(action) = choose(copy) {
                    steps.push(Step {
                        skill,
                        destination,
                        action,
                    });
                }
            }
        }
        Ok(Self { steps })
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// Skills del plan, sin repetir y en orden alfabético.
    pub fn skills(&self) -> BTreeSet<&'a SkillName> {
        self.steps.iter().map(|step| &step.skill.name).collect()
    }

    pub fn keep_only(mut self, names: &BTreeSet<SkillName>) -> Self {
        self.steps.retain(|step| names.contains(&step.skill.name));
        self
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

fn has_skills_folder(root: &ProjectRoot, destination: Destination) -> Result<bool, ProjectError> {
    Ok(is_real_folder(&root.path().join(destination.base()))?
        && is_real_folder(&root.path().join(destination.skills_folder()))?)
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
