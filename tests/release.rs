//! Publicación y actualización con el repositorio real. Necesitan red y una sesión de `gh`:
//! `cargo test -- --ignored`
//!
//! Lo que modifica GitHub (subir etiquetas, relanzar ejecuciones) solo se hace si además
//! `E2E_PUBLISH=1`.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::CommandBuilder;
use support::{Origin, Sandbox, Terminal};

const REPOSITORY: &str = "dper94/dper-stack-cli";
const BINARY_NAME: &str = "dper-stack-x86_64-linux";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

fn sandbox(task: &str) -> Sandbox {
    Sandbox::for_spec("002", task, &Origin::default())
}

fn may_publish() -> bool {
    std::env::var("E2E_PUBLISH").is_ok_and(|value| value == "1")
}

fn execute(folder: &Path, program: &str, args: &[&str]) -> Output {
    let mut command = Command::new(program);
    command.args(args).current_dir(folder).output().unwrap()
}

fn succeed(folder: &Path, program: &str, args: &[&str]) -> String {
    let output = execute(folder, program, args);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{program} {args:?}: {errors}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn api(path: &str, query: &str) -> String {
    let path = format!("repos/{REPOSITORY}/{path}");
    succeed(Path::new("."), "gh", &["api", &path, "--jq", query])
}

fn is_published(tag: &str) -> bool {
    let path = format!("repos/{REPOSITORY}/releases/tags/{tag}");
    let output = execute(Path::new("."), "gh", &["api", &path, "--silent"]);
    if output.status.success() {
        return true;
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(errors.contains("HTTP 404"), "{errors}");
    false
}

/// Identificador de la ejecución del workflow que lanzó una etiqueta.
fn run_of(tag: &str) -> Option<String> {
    let path = format!("actions/runs?event=push&branch={tag}");
    let id = api(&path, ".workflow_runs[0].id // empty");
    (!id.is_empty()).then_some(id)
}

/// Espera a que termine una ejecución y devuelve su resultado.
fn conclusion_of(tag: &str, attempt: u32) -> (String, String) {
    let started = Instant::now();
    loop {
        let run = run_of(tag);
        assert!(
            run.is_some() || started.elapsed() < Duration::from_secs(3 * 60),
            "GitHub no lanzó ninguna ejecución para {tag}"
        );
        if let Some(id) = run {
            let query = r#""\(.run_attempt) \(.status) \(.conclusion)""#;
            let state = api(&format!("actions/runs/{id}"), query);
            let prefix = format!("{attempt} completed ");
            if let Some(conclusion) = state.strip_prefix(&prefix) {
                return (id, conclusion.to_owned());
            }
        }
        assert!(
            started.elapsed() < Duration::from_secs(25 * 60),
            "{tag} no terminó a tiempo"
        );
        thread::sleep(Duration::from_secs(5));
    }
}

/// Copia el código a una carpeta temporal y cambia la versión declarada.
fn copy_with_version(repository: &Path, version: &str) {
    for file in ["Cargo.toml", "Cargo.lock"] {
        let path = repository.join(file);
        let text = fs::read_to_string(&path).unwrap();
        let old = format!("name = \"dper-stack\"\nversion = \"{CURRENT}\"");
        assert!(text.contains(&old), "{file} no declara la versión esperada");
        let new = format!("name = \"dper-stack\"\nversion = \"{version}\"");
        fs::write(path, text.replace(&old, &new)).unwrap();
    }
}

fn clone_into(folder: &Path) -> PathBuf {
    let source = env!("CARGO_MANIFEST_DIR");
    succeed(folder, "git", &["clone", "--quiet", source, "copia"]);
    folder.join("copia")
}

/// Etiquetas temporales en GitHub. Se borran al terminar, también si el test falla.
struct TemporaryTags {
    repository: PathBuf,
    tags: Vec<&'static str>,
}

impl TemporaryTags {
    fn push(&mut self, tag: &'static str) {
        succeed(&self.repository, "git", &["tag", tag]);
        self.tags.push(tag);
        succeed(&self.repository, "git", &["push", "--quiet", "origin", tag]);
    }
}

impl Drop for TemporaryTags {
    fn drop(&mut self) {
        for tag in &self.tags {
            let reference = format!(":refs/tags/{tag}");
            let args = ["push", "--quiet", "origin", &reference];
            let output = execute(&self.repository, "git", &args);
            if !output.status.success() {
                eprintln!("No se pudo borrar la etiqueta {tag}: bórrala a mano.");
            }
        }
    }
}

#[test]
#[ignore = "sube etiquetas temporales al repositorio real; exige E2E_PUBLISH=1"]
fn t08_rejected_release() {
    if !may_publish() {
        eprintln!("Omitido: sin E2E_PUBLISH=1 no se modifica GitHub.");
        return;
    }
    const MISMATCHED: &str = "v0.0.1";
    const BROKEN: &str = "v0.0.2";
    let sandbox = sandbox("T-08");
    let repository = clone_into(sandbox.root());
    let url = format!("https://github.com/{REPOSITORY}.git");
    succeed(&repository, "git", &["remote", "set-url", "origin", &url]);
    let remote = succeed(&repository, "git", &["ls-remote", "--tags", "origin"]);
    for tag in [MISMATCHED, BROKEN] {
        assert!(!remote.contains(tag), "{tag} ya existe");
    }
    let mut tags = TemporaryTags {
        repository: repository.clone(),
        tags: Vec::new(),
    };

    // La etiqueta no coincide con Cargo.toml.
    tags.push(MISMATCHED);

    // Coincide, pero hay un test que falla.
    copy_with_version(&repository, &BROKEN[1..]);
    let failing = "#[test]\nfn falla() {\n    panic!(\"fallo a propósito\");\n}\n";
    fs::write(repository.join("tests/a_propósito.rs"), failing).unwrap();
    succeed(&repository, "git", &["add", "--all"]);
    let message = "Prueba: publicación con un test que falla";
    succeed(&repository, "git", &["commit", "--quiet", "-m", message]);
    tags.push(BROKEN);

    for (tag, expected) in [
        (MISMATCHED, vec![MISMATCHED, CURRENT]),
        (BROKEN, vec!["fallo a propósito"]),
    ] {
        let (id, conclusion) = conclusion_of(tag, 1);
        let log = succeed(
            sandbox.root(),
            "gh",
            &["run", "view", &id, "--repo", REPOSITORY, "--log-failed"],
        );
        sandbox.record(&format!("## {tag}: {conclusion}\n{log}"));
        assert_eq!(conclusion, "failure", "{tag}");
        for text in expected {
            assert!(log.contains(text), "{tag}: falta «{text}» en el registro");
        }
        assert!(!is_published(tag), "{tag} se publicó");
    }
}

/// Descarga la última release sin pasar por el CLI y devuelve la ruta del programa.
fn download_release(folder: &Path) -> PathBuf {
    let args = ["release", "download", "--repo", REPOSITORY];
    succeed(folder, "gh", &args);
    succeed(folder, "chmod", &["+x", BINARY_NAME]);
    folder.join(BINARY_NAME)
}

#[test]
#[ignore = "necesita red, una sesión de gh y la versión publicada"]
fn t09_published_release() {
    let sandbox = sandbox("T-09");
    let tag = format!("v{CURRENT}");
    let (id, _) = conclusion_of_any_attempt(&tag);
    let first = api(&format!("actions/runs/{id}/attempts/1"), ".conclusion");
    assert_eq!(first, "success", "la primera ejecución no publicó");

    let program = download_release(&sandbox.project());
    assert_eq!(sandbox.names("").len(), 2, "{:?}", sandbox.names(""));
    let checksum = format!("{BINARY_NAME}.sha256");
    succeed(&sandbox.project(), "sha256sum", &["--check", &checksum]);
    let program = program.to_str().unwrap();
    let version = succeed(sandbox.root(), program, &["--version"]);
    assert_eq!(version, format!("dper-stack {CURRENT}"));
    let dynamic = succeed(sandbox.root(), "readelf", &["--dynamic", program]);
    assert!(!dynamic.contains("NEEDED"), "{dynamic}");
    sandbox.record(&format!("{version}\n{dynamic}"));

    if !may_publish() {
        eprintln!("Sin E2E_PUBLISH=1 no se relanza la publicación.");
        return;
    }
    let details = "[.id, .updated_at, (.assets[] | .id, .updated_at, .digest)]";
    let release = format!("releases/tags/{tag}");
    let before = api(&release, details);
    let (_, attempts) = conclusion_of_any_attempt(&tag);
    succeed(
        sandbox.root(),
        "gh",
        &["run", "rerun", &id, "--repo", REPOSITORY],
    );
    let (_, conclusion) = conclusion_of(&tag, attempts + 1);
    assert_eq!(conclusion, "failure", "publicó dos veces la misma versión");
    assert_eq!(api(&release, details), before, "la release cambió");
    sandbox.record(&format!("Relanzada: {conclusion}; la release no cambió"));
}

/// Ejecución de una etiqueta y cuántos intentos lleva.
fn conclusion_of_any_attempt(tag: &str) -> (String, u32) {
    let id = run_of(tag).unwrap_or_else(|| panic!("{tag} no tiene ninguna ejecución"));
    let attempts = api(&format!("actions/runs/{id}"), ".run_attempt");
    (id, attempts.parse().unwrap())
}

#[test]
#[ignore = "necesita red, una sesión de gh y la versión publicada"]
fn t10_readme_install() {
    let sandbox = sandbox("T-10");
    let readme = include_str!("../README.md");
    let install = readme
        .lines()
        .find(|line| line.contains("gh release download"))
        .expect("el README no tiene el comando de instalación");
    let home = sandbox.root().join("home");
    let real_home = std::env::var("HOME").unwrap();
    let output = Command::new("sh")
        .args(["-c", install])
        .current_dir(sandbox.project())
        .env("HOME", &home)
        .env("GH_CONFIG_DIR", format!("{real_home}/.config/gh"))
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    sandbox.record(&format!("$ {install}\n{errors}"));
    assert!(output.status.success(), "{errors}");

    let program = home.join(".local/bin/dper-stack");
    let version = succeed(&home, program.to_str().unwrap(), &["--version"]);
    assert_eq!(version, format!("dper-stack {CURRENT}"));
    for text in [
        "command -v dper-stack",
        "cargo uninstall dper-stack",
        "git push origin v",
    ] {
        assert!(readme.contains(text), "el README no explica «{text}»");
    }
}

#[test]
#[ignore = "necesita red, una sesión de gh y la versión publicada"]
fn feature() {
    let sandbox = sandbox("feature");

    // El mismo código, compilado como una versión anterior.
    let source = sandbox.root().join("codigo");
    fs::create_dir(&source).unwrap();
    for item in ["Cargo.toml", "Cargo.lock", "src", "assets"] {
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join(item);
        let args = ["-r", from.to_str().unwrap(), "."];
        succeed(&source, "cp", &args);
    }
    copy_with_version(&source, "0.1.9");
    let args = ["build", "--locked", "--quiet", "--target-dir", "target"];
    succeed(&source, env!("CARGO"), &args);
    let program = source.join("target/debug/dper-stack");
    let terminal = |args: &[&str]| {
        let mut command = CommandBuilder::new(&program);
        command.args(args);
        command.env("TERM", "xterm-256color");
        command.cwd(sandbox.project());
        Terminal::start(command)
    };
    let notice = format!("Hay una versión nueva: {CURRENT} (tienes la 0.1.9)");

    let end = terminal(&["list"]).finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0);
    assert!(end.text.contains(&notice), "{}", end.text);

    let mut menu = terminal(&[]);
    sandbox.record(&menu.wait_for(&notice));
    menu.choose(&format!("Actualizar a {CURRENT}"));
    let end = menu.finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0, "{}", end.text);
    let published = download_release(&sandbox.project());
    assert!(fs::read(&program).unwrap() == fs::read(published).unwrap());

    let end = terminal(&["update"]).finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0);
    assert!(end.text.contains("No hay ninguna versión más nueva"));
    assert!(end.text.contains(CURRENT));
}
