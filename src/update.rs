use std::env;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::github::{self, GithubError};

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
}

pub enum Replacement {
    Done,
    Interrupted,
}

pub enum UpdateError {
    Github(GithubError),
    NoReleases,
    IncompleteRelease { version: Version },
    UnreadableRelease { detail: String },
    CorruptDownload,
    CannotReplace { path: PathBuf, source: io::Error },
}

pub fn latest_release() -> Result<Release, UpdateError> {
    let releases = format!("https://github.com/{REPOSITORY}/releases");
    let target = github::redirect_target(&format!("{releases}/latest"))
        .map_err(UpdateError::Github)?
        .unwrap_or_default();
    if target == releases {
        return Err(UpdateError::NoReleases);
    }
    let tag = target
        .strip_prefix(&format!("{releases}/tag/"))
        .unwrap_or(&target);
    let version = Version::from_tag(tag).ok_or_else(|| UpdateError::UnreadableRelease {
        detail: tag.to_owned(),
    })?;
    Ok(Release { version })
}

pub fn replace_program(
    release: &Release,
    interrupted: &AtomicBool,
) -> Result<Replacement, UpdateError> {
    let checksum = download(release.version, CHECKSUM);
    if interrupted.load(Ordering::SeqCst) {
        return Ok(Replacement::Interrupted);
    }
    let checksum = checksum?;
    let binary = download(release.version, BINARY);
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

fn download(version: Version, file: &str) -> Result<Vec<u8>, UpdateError> {
    let url = format!("https://github.com/{REPOSITORY}/releases/download/v{version}/{file}");
    github::download(&url).map_err(|error| match error {
        GithubError::Rejected { status: 404 } => UpdateError::IncompleteRelease { version },
        error => UpdateError::Github(error),
    })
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
