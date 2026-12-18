//! Peticiones a GitHub con la sesión de `gh`.

use std::io;
use std::process::{Command, Stdio};

pub enum GhError {
    Missing,
    NotLoggedIn,
    Forbidden { detail: String },
    NotFound { detail: String },
    Failed { detail: String },
}

/// Pide `path` a la API de GitHub. `options` son opciones adicionales de `gh api`.
pub fn api(path: &str, options: &[&str]) -> Result<Vec<u8>, GhError> {
    let output = Command::new("gh")
        .args(["api", "--hostname", "github.com", path])
        .args(options)
        .env("GH_PROMPT_DISABLED", "1")
        // La depuración de gh escribiría las peticiones en su salida de error.
        .env_remove("GH_DEBUG")
        .env_remove("DEBUG")
        .env_remove("GH_FORCE_TTY")
        .stdin(Stdio::null())
        .output()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => GhError::Missing,
            _ => GhError::Failed {
                detail: error.to_string(),
            },
        })?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(explain_failure(
        output.status.code(),
        &String::from_utf8_lossy(&output.stderr),
    ))
}

/// `gh` usa el código 4 cuando falta la sesión; el resto solo se distingue por su mensaje.
fn explain_failure(code: Option<i32>, stderr: &str) -> GhError {
    let detail = stderr
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("gh no dio más información")
        .to_owned();
    if code == Some(4) || stderr.contains("HTTP 401") {
        GhError::NotLoggedIn
    } else if stderr.contains("HTTP 403") {
        GhError::Forbidden { detail }
    } else if stderr.contains("HTTP 404") {
        GhError::NotFound { detail }
    } else {
        GhError::Failed { detail }
    }
}
