mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use portable_pty::CommandBuilder;
use support::{BINARY_NAME, CHECKSUM_NAME, Origin, Run, Sandbox, Terminal};

const REPOSITORY: &str = "dper94/dper-stack-cli";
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
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/publish.sh");
        fs::create_dir(project.folder.join("scripts")).unwrap();
        fs::copy(script, project.folder.join("scripts/publish.sh")).unwrap();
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
        let mut command = Command::new(self.folder.join("scripts/publish.sh"));
        let path = std::env::var("PATH").unwrap();
        let bin = self.sandbox.root().join("bin");
        command
            .current_dir(self.sandbox.root())
            .env("PATH", format!("{}:{path}", bin.display()))
            .env_remove("CARGO_TARGET_DIR");
        self.sandbox.run_command(command, &["(publish.sh)"])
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
    let mut files: Vec<String> = fs::read_dir(&project.published)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(files, [BINARY_NAME, CHECKSUM_NAME, "orden"]);
    assert_distributable(&project.published, "1.2.3");
}

fn download_release(folder: &Path, tag: &str) {
    for file in [BINARY_NAME, CHECKSUM_NAME] {
        let url = format!("https://github.com/{REPOSITORY}/releases/download/{tag}/{file}");
        succeed(folder, "curl", &["-fsSLO", &url]);
    }
}

#[test]
#[ignore = "necesita red y la versión publicada"]
fn t09_published_release() {
    let sandbox = sandbox("T-09");
    let latest = format!("https://github.com/{REPOSITORY}/releases/latest");
    let args = ["-fsS", "-o", "/dev/null", "-w", "%{redirect_url}", &latest];
    let target = succeed(sandbox.root(), "curl", &args);
    let tag = format!("v{CURRENT}");
    assert!(
        target.ends_with(&format!("/releases/tag/{tag}")),
        "{target}"
    );
    download_release(&sandbox.project(), &tag);
    assert_distributable(&sandbox.project(), CURRENT);
    sandbox.record(&target);
}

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
fn t10_update_previous_release() {
    let sandbox = Sandbox::for_spec("003", "T-10", &Origin::default());
    let previous = sandbox.root().join("anterior");
    let published = sandbox.root().join("publicado");
    fs::create_dir(&previous).unwrap();
    fs::create_dir(&published).unwrap();
    download_release(&previous, "v0.2.0");
    assert_distributable(&previous, "0.2.0");
    download_release(&published, &format!("v{CURRENT}"));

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
#[ignore = "necesita red y la versión publicada"]
fn feature() {
    let sandbox = sandbox("feature");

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
    download_release(&sandbox.project(), &format!("v{CURRENT}"));
    let published = sandbox.project().join(BINARY_NAME);
    assert!(fs::read(&program).unwrap() == fs::read(published).unwrap());

    let end = terminal(&["update"]).finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0);
    assert!(end.text.contains("No hay ninguna versión más nueva"));
    assert!(end.text.contains(CURRENT));
}

#[test]
#[ignore = "necesita red, una sesión de gh y los repositorios públicos"]
fn t11_public_repositories() {
    let sandbox = Sandbox::for_spec("004", "T-11", &Origin::default());
    let root = sandbox.root();
    for repository in ["dper94/dper-stack", REPOSITORY] {
        let query = |path: &str, filter: &str| {
            let path = format!("repos/{repository}{path}");
            let answer = succeed(root, "gh", &["api", &path, "--jq", filter]);
            sandbox.record(&format!("{path} {filter}\n{answer}"));
            answer
        };
        let page = format!("https://github.com/{repository}");
        succeed(root, "curl", &["-fsS", "-o", "/dev/null", &page]);
        let state = "[.full_name, .visibility, .license.spdx_id, .default_branch] | join(\" \")";
        assert_eq!(query("", state), format!("{repository} public MIT main"));
        let scanning = ".security_and_analysis | [.secret_scanning.status, \
                        .secret_scanning_push_protection.status] | join(\" \")";
        assert_eq!(query("", scanning), "enabled enabled");
        assert_eq!(
            query("/rules/branches/main", "[.[].type] | sort | join(\" \")"),
            "deletion non_fast_forward pull_request"
        );
        let id = query("/rulesets", ".[0].id");
        let rules =
            "[.enforcement, (.bypass_actors | length), .current_user_can_bypass] | join(\" \")";
        assert_eq!(query(&format!("/rulesets/{id}"), rules), "active 0 never");
    }
}

#[test]
#[ignore = "necesita red, una sesión de gh y la versión publicada"]
fn t12_update_from_0_6_0() {
    let sandbox = Sandbox::for_spec("004", "T-12", &Origin::default());
    let folder = sandbox.root().join("anterior");
    fs::create_dir(&folder).unwrap();
    download_release(&folder, "v0.6.0");
    assert_distributable(&folder, "0.6.0");
    let program = folder.join(BINARY_NAME);
    let answer = succeed(&sandbox.project(), program.to_str().unwrap(), &["update"]);
    sandbox.record(&answer);
    assert!(answer.contains(&format!("de la 0.6.0 a la {CURRENT}")));
    download_release(&sandbox.project(), &format!("v{CURRENT}"));
    let published = sandbox.project().join(BINARY_NAME);
    assert!(fs::read(&program).unwrap() == fs::read(published).unwrap());

    let tools = sandbox.root().join("solo-curl");
    fs::create_dir(&tools).unwrap();
    std::os::unix::fs::symlink("/usr/bin/curl", tools.join("curl")).unwrap();
    for (args, expected) in [
        (["list"], "idea-to-spec"),
        (["update"], "No hay ninguna versión más nueva"),
    ] {
        let mut command = Command::new(&program);
        command
            .args(args)
            .current_dir(sandbox.project())
            .env("PATH", &tools);
        let run = sandbox.run_command(command, &args);
        assert_eq!(run.code, Some(0), "{}", run.all());
        assert!(run.stdout.contains(expected), "{}", run.all());
    }
}
