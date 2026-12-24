use std::io;
use std::process::{Command, Stdio};

const COMMON_OPTIONS: [&str; 9] = [
    "--disable",
    "--silent",
    "--show-error",
    "--proto",
    "=https",
    "--proto-redir",
    "=https",
    "--connect-timeout",
    "10",
];

pub enum GithubError {
    CurlMissing,
    Unreachable { detail: String },
    Rejected { status: u16 },
}

struct Answer {
    stdout: Vec<u8>,
    stderr: String,
}

pub fn download(url: &str) -> Result<Vec<u8>, GithubError> {
    let options = [
        "--location",
        "--speed-limit",
        "1",
        "--speed-time",
        "30",
        "--write-out",
        "%{stderr}\\n%{http_code}",
    ];
    let answer = curl(&options, url)?;
    let status = answer.stderr.lines().last().unwrap_or_default();
    match parse_status(status)? {
        200..=299 => Ok(answer.stdout),
        status => Err(GithubError::Rejected { status }),
    }
}

pub fn redirect_target(url: &str) -> Result<Option<String>, GithubError> {
    let options = [
        "--max-time",
        "15",
        "--output",
        "/dev/null",
        "--write-out",
        "%{http_code} %{redirect_url}",
    ];
    let answer = curl(&options, url)?;
    let text = String::from_utf8_lossy(&answer.stdout);
    let (status, target) = text.split_once(' ').unwrap_or((&text, ""));
    match parse_status(status)? {
        200..=299 => Ok(None),
        300..=399 => Ok(Some(target.trim().to_owned())),
        status => Err(GithubError::Rejected { status }),
    }
}

fn curl(options: &[&str], url: &str) -> Result<Answer, GithubError> {
    let output = Command::new("curl")
        .args(COMMON_OPTIONS)
        .args(options)
        .args(["--url", url])
        .stdin(Stdio::null())
        .output()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => GithubError::CurlMissing,
            _ => GithubError::Unreachable {
                detail: error.to_string(),
            },
        })?;
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if output.status.success() {
        return Ok(Answer {
            stdout: output.stdout,
            stderr,
        });
    }
    let detail = stderr
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("curl no dio más información");
    Err(GithubError::Unreachable {
        detail: detail.to_owned(),
    })
}

fn parse_status(text: &str) -> Result<u16, GithubError> {
    text.trim().parse().map_err(|_| GithubError::Unreachable {
        detail: "curl no indicó el código de la respuesta".to_owned(),
    })
}
