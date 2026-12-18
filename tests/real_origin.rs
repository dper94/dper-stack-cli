//! Recorrido completo contra el repositorio real. Necesita red y una sesión de `gh`:
//! `cargo test -- --ignored`

mod support;

use std::fs;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use portable_pty::CommandBuilder;
use support::{AGENTS, BINARY, CLAUDE, ENTER, Origin, Run, Sandbox, Terminal, read_files};

#[test]
#[ignore = "necesita red y una sesión de gh"]
fn feature() {
    let sandbox = Sandbox::new("feature", &Origin::default());

    // Referencia obtenida sin pasar por el CLI.
    let expected = sandbox.root().join("esperado");
    fs::create_dir(&expected).unwrap();
    let downloaded = Command::new("sh")
        .args([
            "-c",
            "gh api repos/dper94/dper-stack/tarball/HEAD | tar xz --strip-components=1",
        ])
        .current_dir(&expected)
        .status()
        .unwrap();
    assert!(downloaded.success());
    let mut skills: Vec<String> = fs::read_dir(&expected)
        .unwrap()
        .map(|entry| entry.unwrap())
        .filter(|entry| entry.path().join("SKILL.md").is_file())
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    skills.sort();
    assert!(skills.len() >= 2, "el recorrido necesita al menos 2 skills");
    let assert_current = |folder: &str, name: &str| {
        let installed = read_files(&sandbox.project().join(folder).join(name));
        assert!(
            installed == read_files(&expected.join(name)),
            "{folder}/{name}"
        );
    };
    let (edited, deleted) = (&skills[0], &skills[1]);

    // Proyecto vacío, desde el menú.
    let mut terminal = install_all_from_menu(&sandbox);
    terminal.send(ENTER);
    let end = terminal.finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0, "{}", end.text);
    for folder in [CLAUDE, AGENTS] {
        assert_eq!(sandbox.names(folder), skills);
        for name in &skills {
            assert_current(folder, name);
        }
    }

    // Conservar los cambios locales e instalar solo lo que falta.
    let edited_file = format!("{CLAUDE}/{edited}/SKILL.md");
    sandbox.write(&edited_file, "mi edición");
    fs::remove_dir_all(sandbox.project().join(CLAUDE).join(deleted)).unwrap();
    let mut terminal = install_all_from_menu(&sandbox);
    terminal.send(ENTER);
    terminal.wait_until("la pregunta", |screen| {
        screen.contains("¿Qué hago con ellas?") && screen.contains("Conservar las mías")
    });
    terminal.choose("Conservar las mías");
    let end = terminal.finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0, "{}", end.text);
    assert_eq!(
        fs::read_to_string(sandbox.project().join(&edited_file)).unwrap(),
        "mi edición"
    );
    assert_current(CLAUDE, deleted);

    // Reemplazar sin preguntar y repetir sin cambios.
    let replaced = run(&sandbox, "project", &["install", "--all", "--yes"]);
    assert_eq!(replaced.code, Some(0), "{}", replaced.all());
    assert_eq!(replaced.stdout.matches("reemplazada ").count(), 1);
    assert_current(CLAUDE, edited);
    let again = run(&sandbox, "project", &["install", "--all"]);
    assert_eq!(again.code, Some(0));
    assert_eq!(
        again.stdout.matches("sin cambios ").count(),
        skills.len() * 2
    );

    // RNF-3: instalación completa en otro proyecto vacío.
    fs::create_dir(sandbox.root().join("otro")).unwrap();
    let started = Instant::now();
    let timed = run(&sandbox, "otro", &["install", "--all"]);
    let elapsed = started.elapsed();
    sandbox.record(&format!("{} skills en {elapsed:?}", skills.len()));
    assert_eq!(timed.code, Some(0));
    assert!(elapsed < Duration::from_secs(15), "tardó {elapsed:?}");
}

/// Llega hasta la elección de herramientas con el `gh` y la sesión reales.
fn install_all_from_menu(sandbox: &Sandbox) -> Terminal {
    let mut terminal = real_terminal(sandbox, &[]);
    terminal.choose("Instalar todas");
    terminal.wait_for("¿Para qué herramientas?");
    terminal
}

fn run(sandbox: &Sandbox, folder: &str, args: &[&str]) -> Run {
    let mut command = Command::new(BINARY);
    command
        .args(args)
        .current_dir(sandbox.root().join(folder))
        .stdin(Stdio::null());
    sandbox.run_command(command, args)
}

#[test]
#[ignore = "necesita red y una sesión de gh"]
fn manage_feature() {
    let sandbox = Sandbox::for_spec("003", "feature", &Origin::default());
    let foreign = format!("{CLAUDE}/ajena/SKILL.md");
    sandbox.write(&foreign, "de otra persona");
    let installed = run(&sandbox, "project", &["install", "--all"]);
    assert_eq!(installed.code, Some(0), "{}", installed.all());
    let skills = sandbox.names(AGENTS);
    assert!(skills.len() >= 2, "el recorrido necesita al menos 2 skills");
    let edited = &skills[0];
    sandbox.write(&format!("{CLAUDE}/{edited}/SKILL.md"), "mi edición");

    // Aviso en `list` y en el menú.
    let end = real_terminal(&sandbox, &["list"]).finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0, "{}", end.text);
    assert!(end.text.contains("Hay 1 skill distinta de dper-stack"));
    let mut terminal = real_terminal(&sandbox, &[]);
    sandbox.record(&terminal.wait_for("Actualizar skills (1)"));
    terminal.choose("Actualizar skills (1)");
    terminal.wait_for("¿Qué skills quieres actualizar?");
    terminal.wait_for(&format!("[x] {edited}"));
    terminal.send(ENTER);
    terminal.wait_until("la pregunta", |screen| {
        screen.contains("¿Las actualizo?") && screen.contains("Cancelar")
    });
    terminal.choose("Actualizar");
    let end = terminal.finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0, "{}", end.text);

    // Referencia obtenida sin pasar por el CLI.
    let expected = sandbox.root().join("esperado");
    fs::create_dir(&expected).unwrap();
    let download = "gh api repos/dper94/dper-stack/tarball/HEAD | tar xz --strip-components=1";
    let mut command = Command::new("sh");
    let status = command
        .args(["-c", download])
        .current_dir(&expected)
        .status();
    assert!(status.unwrap().success());
    for folder in [CLAUDE, AGENTS] {
        for name in &skills {
            let files = read_files(&sandbox.project().join(folder).join(name));
            assert!(files == read_files(&expected.join(name)), "{folder}/{name}");
        }
    }

    // Eliminar una y después el resto.
    let removed = run(&sandbox, "project", &["remove", "--yes", edited]);
    assert_eq!(removed.code, Some(0), "{}", removed.all());
    assert_eq!(sandbox.names(AGENTS), skills[1..]);
    let removed = run(&sandbox, "project", &["remove", "--all", "--yes"]);
    assert_eq!(removed.code, Some(0), "{}", removed.all());
    assert!(sandbox.names(AGENTS).is_empty());
    assert_eq!(sandbox.names(CLAUDE), ["ajena"]);
    let foreign = fs::read_to_string(sandbox.project().join(foreign)).unwrap();
    assert_eq!(foreign, "de otra persona");
}

/// Terminal con el `gh` y la sesión reales.
fn real_terminal(sandbox: &Sandbox, args: &[&str]) -> Terminal {
    let mut command = CommandBuilder::new(BINARY);
    command.args(args);
    command.env("TERM", "xterm-256color");
    command.cwd(sandbox.project());
    let terminal = Terminal::start(command);
    if args.is_empty() {
        terminal.wait_for("Enter elegir");
    }
    terminal
}
