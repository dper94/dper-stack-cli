//! Aplica un plan dejando siempre skills completas: la versión anterior o la nueva.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use rustix::fs::{CWD, RenameFlags, renameat_with};
use tempfile::TempDir;

use crate::origin::{Skill, SkillName};
use crate::project::{Action, Destination, Plan, ProjectRoot, Step};

pub enum Outcome {
    Created,
    Replaced,
    Removed,
    Unchanged,
    Skipped,
    Failed { cause: io::Error },
    NotAttempted,
}

pub struct StepResult {
    pub skill: SkillName,
    pub destination: Destination,
    pub outcome: Outcome,
}

pub struct Report {
    pub results: Vec<StepResult>,
    /// Carpetas temporales que no se pudieron borrar.
    pub leftovers: Vec<PathBuf>,
}

impl Report {
    pub fn is_success(&self) -> bool {
        !self.results.iter().any(|result| {
            matches!(
                result.outcome,
                Outcome::Failed { .. } | Outcome::NotAttempted
            )
        })
    }
}

pub fn apply(root: &ProjectRoot, plan: &Plan<'_>, interrupted: &AtomicBool) -> Report {
    let mut staging = Staging::default();
    let prepared = staging.prepare(root, plan, interrupted);
    let mut failure = match prepared {
        Ok(()) => None,
        Err(Stopped::Interrupted) => Some((usize::MAX, None)),
        Err(Stopped::Failed { step, cause }) => Some((step, Some(cause))),
    };

    let mut results = Vec::new();
    for (index, step) in plan.steps().iter().enumerate() {
        let outcome = match step.action {
            Action::KeepIdentical => Outcome::Unchanged,
            Action::SkipRejected => Outcome::Skipped,
            Action::Create | Action::Replace | Action::Remove { .. } => match &mut failure {
                Some((failed, cause)) if *failed == index => match cause.take() {
                    Some(cause) => Outcome::Failed { cause },
                    None => Outcome::NotAttempted,
                },
                Some(_) => Outcome::NotAttempted,
                None if interrupted.load(Ordering::SeqCst) => Outcome::NotAttempted,
                None => match place(root, &staging, step) {
                    Ok(outcome) => outcome,
                    Err(cause) => Outcome::Failed { cause },
                },
            },
        };
        results.push(StepResult {
            skill: step.skill.name.clone(),
            destination: step.destination,
            outcome,
        });
    }

    Report {
        results,
        leftovers: staging.clean(),
    }
}

enum Stopped {
    Interrupted,
    Failed { step: usize, cause: io::Error },
}

/// Copias completas a la espera de ocupar su sitio y skills ya retiradas. Viven junto a `skills/`, en el mismo
/// sistema de archivos, pero fuera de ella para que las herramientas no las lean.
#[derive(Default)]
struct Staging {
    folders: BTreeMap<Destination, TempDir>,
    created_bases: Vec<PathBuf>,
}

impl Staging {
    fn prepare(
        &mut self,
        root: &ProjectRoot,
        plan: &Plan<'_>,
        interrupted: &AtomicBool,
    ) -> Result<(), Stopped> {
        for (index, step) in plan.steps().iter().enumerate() {
            if matches!(step.action, Action::KeepIdentical | Action::SkipRejected) {
                continue;
            }
            let failed = |cause| Stopped::Failed { step: index, cause };
            let folder = self
                .folder(root, step.destination)
                .map_err(failed)?
                .join(step.skill.name.as_str());
            if matches!(step.action, Action::Remove { .. }) {
                continue;
            }
            if !write_skill(step.skill, &folder, interrupted).map_err(failed)? {
                return Err(Stopped::Interrupted);
            }
        }
        Ok(())
    }

    fn folder(&mut self, root: &ProjectRoot, destination: Destination) -> io::Result<&Path> {
        if !self.folders.contains_key(&destination) {
            let base = root.path().join(destination.base());
            if create_folder(&base)? {
                self.created_bases.push(base.clone());
            }
            let folder = tempfile::Builder::new()
                .prefix(".dper-stack-")
                .tempdir_in(&base)?;
            self.folders.insert(destination, folder);
        }
        Ok(self.folders[&destination].path())
    }

    fn clean(self) -> Vec<PathBuf> {
        let mut leftovers = Vec::new();
        for folder in self.folders.into_values() {
            let path = folder.path().to_owned();
            if folder.close().is_err() {
                leftovers.push(path);
            }
        }
        for base in self.created_bases {
            // Solo se borra si quedó vacía, es decir, si no se llegó a instalar nada.
            let _ = fs::remove_dir(base);
        }
        leftovers
    }
}

/// Devuelve `false` si se interrumpió antes de terminar.
fn write_skill(skill: &Skill, folder: &Path, interrupted: &AtomicBool) -> io::Result<bool> {
    for (relative, file) in &skill.files {
        if interrupted.load(Ordering::SeqCst) {
            return Ok(false);
        }
        let path = folder.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(if file.executable { 0o777 } else { 0o666 })
            .open(&path)?
            .write_all(&file.contents)?;
    }
    Ok(true)
}

fn place(root: &ProjectRoot, staging: &Staging, step: &Step<'_>) -> io::Result<Outcome> {
    let name = step.skill.name.as_str();
    let prepared = staging.folders[&step.destination].path().join(name);
    let skills_folder = root.path().join(step.destination.skills_folder());
    let installed = skills_folder.join(name);
    if matches!(step.action, Action::Remove { .. }) {
        // Retirarla también es una sola operación. Se borra después, ya fuera de `skills/`.
        renameat_with(CWD, &installed, CWD, &prepared, RenameFlags::NOREPLACE)?;
        return Ok(Outcome::Removed);
    }
    create_folder(&skills_folder)?;
    // El intercambio es una sola operación del sistema: la skill nunca falta ni queda a medias,
    // y la versión anterior acaba en la carpeta temporal.
    let (flags, outcome) = match step.action {
        Action::Replace => (RenameFlags::EXCHANGE, Outcome::Replaced),
        _ => (RenameFlags::NOREPLACE, Outcome::Created),
    };
    renameat_with(CWD, &prepared, CWD, &installed, flags)?;
    Ok(outcome)
}

/// Indica si la carpeta es nueva.
fn create_folder(path: &Path) -> io::Result<bool> {
    match fs::create_dir(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(error),
    }
}
