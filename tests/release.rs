//! Publicación y actualización. Los tests ignorados solo leen el repositorio real y necesitan
//! red y una sesión de `gh`: `cargo test -- --ignored`

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use portable_pty::CommandBuilder;
use support::{Origin, Run, Sandbox, Terminal};

const REPOSITORY: &str = "dper94/dper-stack-cli";
const BINARY_NAME: &str = "dper-stack-x86_64-linux";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

fn sandbox(task: &str) -> Sandbox {
    Sandbox::for_spec("002", task, &Origin::default())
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

/// Comprueba la suma, la versión y que arranca en un sistema sin ninguna librería.
fn assert_distributable(folder: &Path, version: &str) {
    let checksum = format!("{BINARY_NAME}.sha256");
    succeed(folder, "sha256sum", &["--check", &checksum]);
    succeed(folder, "chmod", &["+x", BINARY_NAME]);
    let dynamic = succeed(folder, "readelf", &["--dynamic", BINARY_NAME]);
    assert!(!dynamic.contains("NEEDED"), "{dynamic}");
    let program = format!("/{BINARY_NAME}");
    let args = ["--ro-bind", BINARY_NAME, &program, &program, "--version"];
    let answer = succeed(folder, "bwrap", &args);
    assert_eq!(answer, format!("dper-stack {version}"));
}

/// Proyecto mínimo con el script real, un `main` remoto en una carpeta y un `gh` que guarda lo
/// que se publicaría.
struct Project<'a> {
    sandbox: &'a Sandbox,
    folder: PathBuf,
    published: PathBuf,
}

impl<'a> Project<'a> {
    fn new(sandbox: &'a Sandbox) -> Self {
        let root = sandbox.root();
        let project = Self {
            sandbox,
            folder: root.join("cli"),
            published: root.join("publicado"),
        };
        fs::create_dir(&project.published).unwrap();
        let gh = root.join("bin/gh");
        let script = format!(
            "#!/bin/sh\necho \"$*\" > '{0}/orden'\ncp \"$4\" \"$5\" '{0}'\n",
            project.published.display()
        );
        fs::write(&gh, script).unwrap();
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();

        succeed(root, "git", &["init", "--quiet", "--bare", "remoto"]);
        succeed(root, "git", &["init", "--quiet", "-b", "main", "cli"]);
        project.git(&["remote", "add", "origin", "../remoto"]);
        project.git(&["config", "user.name", "Prueba"]);
        project.git(&["config", "user.email", "prueba@example.com"]);
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/publicar.sh");
        fs::create_dir(project.folder.join("scripts")).unwrap();
        fs::copy(script, project.folder.join("scripts/publicar.sh")).unwrap();
        project.write(".gitignore", "target\n");
        let manifest =
            "[package]\nname = \"dper-stack\"\nversion = \"1.2.3\"\nedition = \"2024\"\n";
        project.write("Cargo.toml", manifest);
        project.write("src/main.rs", Self::MAIN);
        project.write("tests/prueba.rs", "#[test]\nfn pasa() {}\n");
        succeed(&project.folder, env!("CARGO"), &["generate-lockfile"]);
        project.push();
        project
    }

    const MAIN: &'static str =
        "fn main() {\n    println!(\"dper-stack {}\", env!(\"CARGO_PKG_VERSION\"));\n}\n";

    fn git(&self, args: &[&str]) -> String {
        succeed(&self.folder, "git", args)
    }

    fn write(&self, path: &str, contents: &str) {
        let path = self.folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn commit(&self) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--no-gpg-sign", "-m", "Cambio"]);
    }

    fn push(&self) {
        self.commit();
        self.git(&["push", "--quiet", "origin", "main"]);
    }

    fn publish(&self) -> Run {
        let mut command = Command::new(self.folder.join("scripts/publicar.sh"));
        let path = std::env::var("PATH").unwrap();
        let bin = self.sandbox.root().join("bin");
        command
            .current_dir(self.sandbox.root())
            .env("PATH", format!("{}:{path}", bin.display()))
            .env_remove("CARGO_TARGET_DIR");
        self.sandbox.run_command(command, &["(publicar.sh)"])
    }

    fn assert_rejected(&self, case: &str, expected: &str) {
        self.sandbox.record(&format!("## {case}"));
        let run = self.publish();
        assert_eq!(run.code, Some(1), "{case}: {}", run.all());
        assert!(run.stderr.contains(expected), "{case}: {}", run.all());
        assert!(run.stderr.contains("No se ha publicado nada"), "{case}");
        let published = fs::read_dir(&self.published).unwrap().count();
        assert_eq!(published, 0, "{case}: llamó a gh");
    }
}

#[test]
fn t08_publish_script() {
    let sandbox = sandbox("T-08");
    let project = Project::new(&sandbox);

    project.write("src/main.rs", "fn main() {}\n");
    project.assert_rejected("cambios sin guardar", "hay cambios sin guardar");
    project.commit();
    project.assert_rejected("commit sin subir", "no coincide con main");

    project.git(&["push", "--quiet", "origin", "main"]);
    project.assert_rejected("versión equivocada", "no la versión 1.2.3");

    project.write("src/main.rs", Project::MAIN);
    let failing = "#[test]\nfn falla() {\n    panic!(\"a propósito\");\n}\n";
    project.write("tests/prueba.rs", failing);
    project.push();
    project.assert_rejected("test que falla", "los tests han fallado");

    // Solo falla al compilar la versión que se publica.
    project.write("tests/prueba.rs", "#[test]\nfn pasa() {}\n");
    let broken = "#[cfg(not(debug_assertions))]\ncompile_error!(\"a propósito\");\n";
    project.write("src/main.rs", &format!("{broken}{}", Project::MAIN));
    project.push();
    project.assert_rejected("compilación que falla", "la compilación ha fallado");

    project.write("src/main.rs", Project::MAIN);
    project.push();
    project.git(&["push", "--quiet", "origin", "main:refs/tags/v1.2.3"]);
    project.assert_rejected("versión repetida", "v1.2.3 ya existe");
    project.git(&["push", "--quiet", "origin", ":refs/tags/v1.2.3"]);

    sandbox.record("## publicación correcta");
    let run = project.publish();
    assert_eq!(run.code, Some(0), "{}", run.all());
    let order = fs::read_to_string(project.published.join("orden")).unwrap();
    let commit = project.git(&["rev-parse", "HEAD"]);
    assert!(order.starts_with("release create v1.2.3 "), "{order}");
    assert!(order.contains(&format!("--repo {REPOSITORY} --target {commit}")));
    assert_distributable(&project.published, "1.2.3");
}

/// Descarga la última release sin pasar por el CLI.
fn download_release(folder: &Path) {
    let args = [
        "release",
        "download",
        "--repo",
        REPOSITORY,
        "--pattern",
        "*",
    ];
    succeed(folder, "gh", &args);
}

#[test]
#[ignore = "necesita red, una sesión de gh y la versión publicada"]
fn t09_published_release() {
    let sandbox = sandbox("T-09");
    let path = format!("repos/{REPOSITORY}/releases/latest");
    let tag = succeed(sandbox.root(), "gh", &["api", &path, "--jq", ".tag_name"]);
    assert_eq!(tag, format!("v{CURRENT}"));
    download_release(&sandbox.project());
    let files = sandbox.names("");
    assert_eq!(files.len(), 2, "{files:?}");
    assert_distributable(&sandbox.project(), CURRENT);
    sandbox.record(&format!("{tag}: {files:?}"));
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
        "./scripts/publicar.sh",
    ] {
        assert!(readme.contains(text), "el README no explica «{text}»");
    }
}

#[test]
#[ignore = "necesita red, una sesión de gh y la versión publicada"]
fn t10_update_previous_release() {
    let sandbox = Sandbox::for_spec("003", "T-10", &Origin::default());
    let previous = sandbox.root().join("anterior");
    let published = sandbox.root().join("publicado");
    fs::create_dir(&previous).unwrap();
    fs::create_dir(&published).unwrap();
    let args = ["release", "download", "v0.2.0", "--repo", REPOSITORY];
    succeed(&previous, "gh", &args);
    assert_distributable(&previous, "0.2.0");
    download_release(&published);

    // Una skill distinta: `update` sin opciones no debe tocarla.
    let skill = ".claude/skills/idea-to-spec/SKILL.md";
    sandbox.write(skill, "mi edición");
    let before = sandbox.snapshot();
    let program = previous.join(BINARY_NAME);
    let program_name = program.to_str().unwrap();
    let answer = succeed(&sandbox.project(), program_name, &["update"]);
    sandbox.record(&answer);
    assert!(answer.contains(&format!("de la 0.2.0 a la {CURRENT}")));
    assert!(fs::read(&program).unwrap() == fs::read(published.join(BINARY_NAME)).unwrap());
    let version = succeed(&sandbox.project(), program_name, &["--version"]);
    assert_eq!(version, format!("dper-stack {CURRENT}"));
    let answer = succeed(&sandbox.project(), program_name, &["update"]);
    assert!(answer.contains("No hay ninguna versión más nueva"));
    assert!(sandbox.snapshot() == before, "cambió las skills");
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
    download_release(&sandbox.project());
    let published = sandbox.project().join(BINARY_NAME);
    assert!(fs::read(&program).unwrap() == fs::read(published).unwrap());

    let end = terminal(&["update"]).finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0);
    assert!(end.text.contains("No hay ninguna versión más nueva"));
    assert!(end.text.contains(CURRENT));
}
