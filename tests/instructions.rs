//! `AGENTS.md`: se instala en la raíz del proyecto y conserva la descripción de cada uno.

mod support;

use std::fs;
use std::os::unix::fs::symlink;

use support::{AGENTS, CLAUDE, ENTER, Origin, Run, Sandbox};

const TEMPLATE: &str =
    "## Descripción del proyecto\n\n[DESCRIPCIÓN DEL PROYECTO]\n\n## 1. Reglas\n\n- Una\n";
const NEWER: &str =
    "## Descripción del proyecto\n\n[DESCRIPCIÓN DEL PROYECTO]\n\n## 1. Reglas\n\n- Una\n- Dos\n";
const DESCRIBED: &str = "## Descripción del proyecto\n\nUna tienda.\n\n```sh\n# arrancar\nmake\n```\n\n## 1. Reglas\n\n- Una\n";
const DESCRIBED_NEWER: &str = "## Descripción del proyecto\n\nUna tienda.\n\n```sh\n# arrancar\nmake\n```\n\n## 1. Reglas\n\n- Una\n- Dos\n";
const FOREIGN: &str = "# Mi proyecto\n\n- Mis reglas\n";
const IMPORT: &str = "@AGENTS.md\n";

fn origin(instructions: &str) -> Origin {
    Origin::sample().file("AGENTS.md", instructions)
}

fn sandbox(task: &str) -> Sandbox {
    Sandbox::for_spec("instructions", task, &origin(TEMPLATE))
}

fn read(sandbox: &Sandbox, file: &str) -> String {
    fs::read_to_string(sandbox.project().join(file)).unwrap()
}

fn exists(sandbox: &Sandbox, file: &str) -> bool {
    fs::symlink_metadata(sandbox.project().join(file)).is_ok()
}

fn succeed(sandbox: &Sandbox, args: &[&str]) -> Run {
    let run = sandbox.run(args);
    assert_eq!(run.code, Some(0), "{}", run.all());
    run
}

#[test]
fn is_listed_and_installed_by_name() {
    let sandbox = sandbox("by-name");
    let list = succeed(&sandbox, &["list"]);
    assert_eq!(list.stdout, "AGENTS.md\nalfa\nmedia\nzeta\n");

    let run = succeed(&sandbox, &["install", "AGENTS.md"]);
    assert!(run.stdout.contains("Raíz del proyecto\n"));
    assert_eq!(sandbox.snapshot().len(), 2);
    assert_eq!(read(&sandbox, "AGENTS.md"), TEMPLATE);
    assert_eq!(read(&sandbox, "CLAUDE.md"), IMPORT);

    let again = succeed(&sandbox, &["install", "AGENTS.md"]);
    assert!(again.stdout.contains("sin cambios"));
}

#[test]
fn claude_file_is_only_created_when_needed() {
    let codex = sandbox("codex");
    succeed(&codex, &["install", "--all", "--tools", "codex"]);
    assert!(exists(&codex, "AGENTS.md"));
    assert!(!exists(&codex, "CLAUDE.md"));

    for file in ["CLAUDE.md", ".claude/CLAUDE.md"] {
        let sandbox = sandbox("claude-existing");
        sandbox.write(file, "mío");
        succeed(&sandbox, &["install", "--all", "--yes"]);
        assert_eq!(read(&sandbox, file), "mío");
        assert!(exists(&sandbox, "AGENTS.md"));
        assert_eq!(exists(&sandbox, "CLAUDE.md"), file == "CLAUDE.md");
    }
}

#[test]
fn missing_file_is_offered_as_an_update() {
    let sandbox = Sandbox::for_spec("instructions", "missing", &Origin::sample());
    succeed(&sandbox, &["install", "--all"]);
    sandbox.set_origin(&origin(TEMPLATE));

    let list = sandbox.terminal(&["list"]).finish();
    assert!(list.text.contains("Hay 1 skill nueva"), "{}", list.text);

    let mut terminal = sandbox.terminal(&[]);
    terminal.wait_for("Actualizar skills (1)");
    terminal.choose("Actualizar skills (1)");
    terminal.wait_for("[x] AGENTS.md (nueva)");
    terminal.send(ENTER);
    terminal.wait_until("la pregunta", |screen| {
        screen.contains("¿Las actualizo?") && screen.contains("Cancelar")
    });
    terminal.choose("Actualizar");
    let end = terminal.finish();
    assert_eq!(end.code, 0, "{}", end.text);
    assert_eq!(read(&sandbox, "AGENTS.md"), TEMPLATE);
    assert_eq!(read(&sandbox, "CLAUDE.md"), IMPORT);
}

#[test]
fn update_keeps_the_project_description() {
    let sandbox = sandbox("description");
    succeed(&sandbox, &["install", "--all"]);
    sandbox.write("AGENTS.md", DESCRIBED);
    let current = succeed(&sandbox, &["update", "--skills"]);
    assert!(current.stdout.contains("ya están al día"));

    sandbox.set_origin(&origin(NEWER));
    let refused = sandbox.run(&["update", "--skills"]);
    assert_eq!(refused.code, Some(1));
    assert!(
        refused
            .stderr
            .contains("AGENTS.md (se conserva la descripción")
    );
    assert_eq!(read(&sandbox, "AGENTS.md"), DESCRIBED);

    succeed(&sandbox, &["update", "--skills", "--yes"]);
    assert_eq!(read(&sandbox, "AGENTS.md"), DESCRIBED_NEWER);
    let current = succeed(&sandbox, &["update", "--skills"]);
    assert!(current.stdout.contains("ya están al día"));
}

#[test]
fn foreign_file_is_never_updated_nor_removed() {
    let sandbox = sandbox("foreign");
    sandbox.write("AGENTS.md", FOREIGN);
    succeed(&sandbox, &["install", "alfa"]);
    succeed(&sandbox, &["update", "--skills", "--yes"]);
    assert_eq!(read(&sandbox, "AGENTS.md"), FOREIGN);
    assert!(!exists(&sandbox, "CLAUDE.md"));
    assert_eq!(sandbox.run(&["remove", "AGENTS.md", "--yes"]).code, Some(1));
    succeed(&sandbox, &["remove", "--all", "--yes"]);
    assert_eq!(read(&sandbox, "AGENTS.md"), FOREIGN);

    let refused = sandbox.run(&["install", "AGENTS.md"]);
    assert_eq!(refused.code, Some(1));
    assert!(refused.stderr.contains("se perderá entero"));
    assert_eq!(read(&sandbox, "AGENTS.md"), FOREIGN);
    succeed(&sandbox, &["install", "AGENTS.md", "--yes"]);
    assert_eq!(read(&sandbox, "AGENTS.md"), TEMPLATE);
}

#[test]
fn links_are_never_followed() {
    let sandbox = sandbox("links");
    sandbox.write("CLAUDE.md", FOREIGN);
    symlink("CLAUDE.md", sandbox.project().join("AGENTS.md")).unwrap();
    let run = sandbox.run(&["install", "--all", "--yes"]);
    assert_eq!(run.code, Some(1));
    assert!(run.stderr.contains("debe ser un archivo normal"));
    assert!(!exists(&sandbox, CLAUDE));
    succeed(&sandbox, &["install", "alfa"]);
    succeed(&sandbox, &["update", "--skills", "--yes"]);
    assert_eq!(read(&sandbox, "CLAUDE.md"), FOREIGN);
}

#[test]
fn remove_deletes_only_what_was_installed() {
    let sandbox = sandbox("remove");
    succeed(&sandbox, &["install", "--all"]);
    sandbox.write("AGENTS.md", DESCRIBED);
    let refused = sandbox.run(&["remove", "AGENTS.md"]);
    assert!(
        refused
            .stderr
            .contains("AGENTS.md (distinta: puede tener cambios tuyos)")
    );
    succeed(&sandbox, &["remove", "AGENTS.md", "--yes"]);
    assert!(!exists(&sandbox, "AGENTS.md"));
    assert!(!exists(&sandbox, "CLAUDE.md"));
    assert_eq!(sandbox.names(AGENTS).len(), 3);

    succeed(&sandbox, &["install", "AGENTS.md"]);
    sandbox.write("CLAUDE.md", "@AGENTS.md\nmío\n");
    succeed(&sandbox, &["remove", "--all", "--yes"]);
    assert!(!exists(&sandbox, "AGENTS.md"));
    assert_eq!(read(&sandbox, "CLAUDE.md"), "@AGENTS.md\nmío\n");
}
