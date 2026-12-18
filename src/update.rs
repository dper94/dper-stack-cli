//! Averigua si hay una versión nueva del CLI y la instala.

use std::env;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::github::{self, GhError};

pub const REPOSITORY: &str = "dper94/dper-stack-cli";
const BINARY: &str = "dper-stack-x86_64-linux";
const CHECKSUM: &str = "dper-stack-x86_64-linux.sha256";

/// El orden de los campos es el de comparación: `0.10.0` es posterior a `0.9.0`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
}

impl Version {
    pub fn installed() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("Cargo.toml declara MAYOR.MENOR.PARCHE")
    }

    fn from_tag(tag: &str) -> Option<Self> {
        Self::parse(tag.strip_prefix('v')?)
    }

    fn parse(text: &str) -> Option<Self> {
        let mut numbers = text.split('.').map(|number| number.parse().ok());
        let version = Self {
            major: numbers.next()??,
            minor: numbers.next()??,
            patch: numbers.next()??,
        };
        numbers.next().is_none().then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Consulta en segundo plano. Un fallo equivale a que no haya versión nueva.
pub struct Check {
    result: Receiver<Option<Version>>,
}

pub enum CheckStatus {
    Pending,
    Finished(Option<Version>),
}

impl Check {
    pub fn start() -> Self {
        let (sender, result) = mpsc::channel();
        thread::spawn(move || {
            let newer = latest_release()
                .ok()
                .map(|release| release.version)
                .filter(|version| *version > Version::installed());
            // Si ya nadie espera la respuesta, no hay nada que hacer con ella.
            let _ = sender.send(newer);
        });
        Self { result }
    }

    pub fn poll(&mut self) -> CheckStatus {
        match self.result.try_recv() {
            Ok(newer) => CheckStatus::Finished(newer),
            Err(TryRecvError::Empty) => CheckStatus::Pending,
            Err(TryRecvError::Disconnected) => CheckStatus::Finished(None),
        }
    }

    pub fn wait(self, limit: Duration) -> Option<Version> {
        self.result.recv_timeout(limit).ok().flatten()
    }
}

pub struct Release {
    pub version: Version,
    /// Identificadores de los archivos en GitHub, si la release los tiene.
    binary: Option<String>,
    checksum: Option<String>,
}

pub enum Replacement {
    Done,
    Interrupted,
}

pub enum UpdateError {
    Github(GhError),
    NoReleases,
    IncompleteRelease { version: Version },
    UnreadableRelease { detail: String },
    CorruptDownload,
    CannotReplace { path: PathBuf, source: io::Error },
}

pub fn latest_release() -> Result<Release, UpdateError> {
    let path = format!("repos/{REPOSITORY}/releases/latest");
    // Una línea con la etiqueta y otra por cada archivo: `<identificador> <nombre>`.
    let query = r#".tag_name, (.assets[] | "\(.id) \(.name)")"#;
    let answer = match github::api(&path, &["--jq", query]) {
        Ok(answer) => answer,
        Err(GhError::NotFound { .. }) => {
            // GitHub responde lo mismo si no hay releases que si no hay acceso.
            github::api(&format!("repos/{REPOSITORY}"), &["--silent"])
                .map_err(UpdateError::Github)?;
            return Err(UpdateError::NoReleases);
        }
        Err(error) => return Err(UpdateError::Github(error)),
    };
    let answer = String::from_utf8_lossy(&answer);
    let mut lines = answer.lines();
    let tag = lines.next().unwrap_or_default();
    let version = Version::from_tag(tag).ok_or_else(|| UpdateError::UnreadableRelease {
        detail: tag.to_owned(),
    })?;
    let mut release = Release {
        version,
        binary: None,
        checksum: None,
    };
    for (id, name) in lines.filter_map(|line| line.split_once(' ')) {
        match name {
            BINARY => release.binary = Some(id.to_owned()),
            CHECKSUM => release.checksum = Some(id.to_owned()),
            _ => {}
        }
    }
    Ok(release)
}

/// Reemplaza el programa en ejecución por el de `release`, en su misma ubicación.
pub fn replace_program(
    release: &Release,
    interrupted: &AtomicBool,
) -> Result<Replacement, UpdateError> {
    let (Some(binary), Some(checksum)) = (&release.binary, &release.checksum) else {
        return Err(UpdateError::IncompleteRelease {
            version: release.version,
        });
    };
    let checksum = download(checksum);
    if interrupted.load(Ordering::SeqCst) {
        return Ok(Replacement::Interrupted);
    }
    let checksum = checksum?;
    let binary = download(binary);
    // Ctrl+C también detiene a `gh`: su fallo no debe mostrarse como un error de descarga.
    if interrupted.load(Ordering::SeqCst) {
        return Ok(Replacement::Interrupted);
    }
    let binary = binary?;
    if !matches_checksum(&binary, &checksum) {
        return Err(UpdateError::CorruptDownload);
    }

    let program = env::current_exe().map_err(|source| UpdateError::CannotReplace {
        path: "dper-stack".into(),
        source,
    })?;
    write_program(&program, &binary, interrupted).map_err(|source| UpdateError::CannotReplace {
        path: program,
        source,
    })
}

fn download(asset: &str) -> Result<Vec<u8>, UpdateError> {
    let path = format!("repos/{REPOSITORY}/releases/assets/{asset}");
    github::api(&path, &["--header", "Accept: application/octet-stream"])
        .map_err(UpdateError::Github)
}

/// `checksum` tiene el formato de `sha256sum`: `<suma en hexadecimal>  <archivo>`.
fn matches_checksum(contents: &[u8], checksum: &[u8]) -> bool {
    let actual: String = Sha256::digest(contents)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let checksum = String::from_utf8_lossy(checksum);
    checksum.split_whitespace().next() == Some(actual.as_str())
}

fn write_program(
    program: &Path,
    contents: &[u8],
    interrupted: &AtomicBool,
) -> io::Result<Replacement> {
    let permissions = fs::metadata(program)?.permissions();
    let folder = program.parent().unwrap_or(Path::new("/"));
    let mut prepared = tempfile::Builder::new()
        .prefix(".dper-stack-")
        .tempfile_in(folder)?;
    prepared.write_all(contents)?;
    prepared.as_file().set_permissions(permissions)?;
    // Sin esto, un apagón tras el cambio de nombre podría dejar un programa vacío.
    prepared.as_file().sync_all()?;
    if interrupted.load(Ordering::SeqCst) {
        return Ok(Replacement::Interrupted);
    }
    // El cambio de nombre es una sola operación: siempre hay un programa completo.
    prepared.persist(program)?;
    Ok(Replacement::Done)
}
