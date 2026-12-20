//! Obtiene las skills actuales del repositorio de origen mediante `gh`.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fmt;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use tar::{Archive, EntryType};

use crate::cli::SkillSelection;
use crate::github::{self, GhError};
use crate::instructions::AGENTS_FILE;

pub const REPOSITORY: &str = "dper94/dper-stack";

/// Nombre de una skill: un único componente de ruta que se puede mostrar sin riesgo.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SkillName(String);

impl SkillName {
    fn parse(component: &OsStr) -> Option<Self> {
        let name = component.to_str()?;
        (!name.chars().any(char::is_control)).then(|| Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SkillName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

pub struct SkillFile {
    pub contents: Vec<u8>,
    pub executable: bool,
}

/// Lo que se puede instalar: una skill o el `AGENTS.md` del origen, que se elige igual que ellas.
pub struct Skill {
    pub name: SkillName,
    pub content: Content,
}

pub enum Content {
    /// Rutas relativas a la carpeta de la skill, sin `..` ni componentes absolutos.
    Folder(BTreeMap<PathBuf, SkillFile>),
    /// Texto de `AGENTS.md`.
    Instructions(String),
}

/// Skills del origen, en orden alfabético. Nunca está vacío.
pub struct Catalog {
    skills: Vec<Skill>,
}

pub struct UnknownSkills {
    pub unknown: Vec<String>,
    pub available: Vec<SkillName>,
}

impl Catalog {
    pub fn skills(&self) -> &[Skill] {
        &self.skills
    }

    pub fn names(&self) -> impl Iterator<Item = &SkillName> {
        self.skills.iter().map(|skill| &skill.name)
    }

    pub fn select(&self, selection: &SkillSelection) -> Result<Vec<&Skill>, UnknownSkills> {
        let names = match selection {
            SkillSelection::All => return Ok(self.skills.iter().collect()),
            SkillSelection::Named(names) => names,
        };
        let available: BTreeSet<&str> = self.names().map(SkillName::as_str).collect();
        let unknown: Vec<String> = names
            .iter()
            .filter(|name| !available.contains(name.as_str()))
            .cloned()
            .collect();
        if !unknown.is_empty() {
            return Err(UnknownSkills {
                unknown,
                available: self.names().cloned().collect(),
            });
        }
        Ok(self
            .skills
            .iter()
            .filter(|skill| names.contains(skill.name.as_str()))
            .collect())
    }
}

pub enum OriginError {
    Github(GhError),
    DownloadFailed { detail: String },
    UnsupportedContent { path: PathBuf },
    NoSkills,
}

pub fn fetch_catalog() -> Result<Catalog, OriginError> {
    read_catalog(&download_snapshot()?)
}

fn download_snapshot() -> Result<Vec<u8>, OriginError> {
    github::api(&format!("repos/{REPOSITORY}/tarball/HEAD"), &[]).map_err(OriginError::Github)
}

fn download_failed(error: io::Error) -> OriginError {
    OriginError::DownloadFailed {
        detail: error.to_string(),
    }
}

#[derive(Default)]
struct Folder {
    files: BTreeMap<PathBuf, SkillFile>,
    unsupported: Option<PathBuf>,
}

fn read_catalog(snapshot: &[u8]) -> Result<Catalog, OriginError> {
    // Se descomprime entero antes de leerlo: así una descarga cortada se detecta aquí.
    let mut archive = Vec::new();
    GzDecoder::new(snapshot)
        .read_to_end(&mut archive)
        .map_err(download_failed)?;

    let mut folders: BTreeMap<SkillName, Folder> = BTreeMap::new();
    let mut instructions = None;
    for entry in Archive::new(archive.as_slice())
        .entries()
        .map_err(download_failed)?
    {
        let mut entry = entry.map_err(download_failed)?;
        let kind = entry.header().entry_type();
        if matches!(kind, EntryType::XGlobalHeader | EntryType::Directory) {
            continue;
        }
        let path = entry.path().map_err(download_failed)?.into_owned();
        if is_instructions(&path) {
            let mut text = String::new();
            if kind != EntryType::Regular || entry.read_to_string(&mut text).is_err() {
                return Err(OriginError::UnsupportedContent { path });
            }
            instructions = Some(text);
            continue;
        }
        let Some((name, file)) = locate_in_skill(&path)? else {
            continue;
        };
        let folder = folders.entry(name).or_default();
        if kind != EntryType::Regular {
            folder.unsupported.get_or_insert(path);
            continue;
        }
        let executable = entry.header().mode().map_err(download_failed)? & 0o100 != 0;
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents).map_err(download_failed)?;
        folder.files.insert(
            file,
            SkillFile {
                contents,
                executable,
            },
        );
    }

    let mut skills = Vec::new();
    for (name, folder) in folders {
        if !folder.files.contains_key(Path::new("SKILL.md")) {
            continue;
        }
        if let Some(path) = folder.unsupported {
            return Err(OriginError::UnsupportedContent { path });
        }
        skills.push(Skill {
            name,
            content: Content::Folder(folder.files),
        });
    }
    if skills.is_empty() {
        return Err(OriginError::NoSkills);
    }
    if let Some(text) = instructions {
        skills.push(Skill {
            name: SkillName(AGENTS_FILE.to_owned()),
            content: Content::Instructions(text),
        });
        skills.sort_by(|a, b| a.name.cmp(&b.name));
    }
    Ok(Catalog { skills })
}

/// Solo cuenta el `AGENTS.md` de la raíz: `<raíz>/AGENTS.md`.
fn is_instructions(path: &Path) -> bool {
    path.components().count() == 2 && path.ends_with(AGENTS_FILE)
}

/// Separa `<raíz>/<skill>/<archivo>`. Devuelve `None` para los archivos sueltos de la raíz.
fn locate_in_skill(path: &Path) -> Result<Option<(SkillName, PathBuf)>, OriginError> {
    let unsupported = || OriginError::UnsupportedContent {
        path: path.to_owned(),
    };
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part),
            _ => return Err(unsupported()),
        }
    }
    let [_, folder, file @ ..] = parts.as_slice() else {
        return Ok(None);
    };
    if file.is_empty() {
        return Ok(None);
    }
    let name = SkillName::parse(folder).ok_or_else(unsupported)?;
    Ok(Some((name, file.iter().collect())))
}
