use std::env;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::github::{self, GhError};

pub const REPOSITORY: &str = "dper94/dper-stack-cli";
const BINARY: &str = "dper-stack-x86_64-linux";
const CHECKSUM: &str = "dper-stack-x86_64-linux.sha256";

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

pub fn find_newer() -> Option<Version> {
    let latest = latest_release().ok()?.version;
    (latest > Version::installed()).then_some(latest)
}

pub struct Release {
    pub version: Version,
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
    let query = r#".tag_name, (.assets[] | "\(.id) \(.name)")"#;
    let answer = match github::api(&path, &["--jq", query]) {
        Ok(answer) => answer,
        Err(GhError::NotFound { .. }) => {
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
    prepared.as_file().sync_all()?;
    if interrupted.load(Ordering::SeqCst) {
        return Ok(Replacement::Interrupted);
    }
    prepared.persist(program)?;
    Ok(Replacement::Done)
}
