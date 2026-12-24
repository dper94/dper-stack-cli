mod support;

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use support::{
    BINARY_NAME, CHECKSUM_NAME, CTRL_C, DOWN, ESC, OFFLINE, Origin, Release, Sandbox, Terminal,
};

const INSTALLED: &str = env!("CARGO_PKG_VERSION");
const BRAIN: &str = include_str!("../assets/brain.txt");

fn sandbox(task: &str) -> Sandbox {
    Sandbox::for_spec("002", task, &Origin::sample())
}

fn version_of(program: &Path) -> String {
    let output = Command::new(program).arg("--version").output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

fn files_next_to(program: &Path) -> usize {
    fs::read_dir(program.parent().unwrap()).unwrap().count()
}

fn state(program: &Path) -> (Vec<u8>, u32, u64, i64) {
    let data = fs::metadata(program).unwrap();
    let contents = fs::read(program).unwrap();
    (contents, data.mode(), data.ino(), data.mtime_nsec())
}

#[test]
fn t01_version() {
    let sandbox = sandbox("T-01");
    for option in ["--version", "-V"] {
        let run = sandbox.run(&[option]);
        assert_eq!(run.code, Some(0));
        assert_eq!(run.stdout, format!("dper-stack {INSTALLED}\n"));
        assert_eq!(run.stderr, "");
    }
    assert_eq!(sandbox.curl_log(), "", "consultó la red");
    let help = sandbox.run(&["--help"]).stdout;
    assert!(help.contains("--version") && help.contains("dper-stack update"));
}

#[test]
fn t02_update() {
    const TOKEN: &str = "ghp_tokenficticio1234567890";
    for (version, through_link) in [("99.0.0", false), ("0.10.0", false), ("99.0.0", true)] {
        let mut sandbox = sandbox("T-02");
        let program = sandbox.install_copy();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o750)).unwrap();
        let link = sandbox.root().join("bin/dper-stack");
        if through_link {
            symlink(&program, &link).unwrap();
            sandbox.use_program(&link);
        }
        let release = Release::runnable(version);
        sandbox.set_release(&release);

        let mut command = sandbox.command(&["update"]);
        command.env("GH_TOKEN", TOKEN);
        let run = sandbox.run_command(command, &["update"]);
        assert_eq!(run.code, Some(0), "{}", run.all());
        assert!(
            run.stdout
                .contains(&format!("de la {INSTALLED} a la {version}"))
        );
        assert!(run.stdout.contains("Vuelve a abrirlo"));
        assert!(!run.all().contains(TOKEN));
        assert_eq!(fs::read(&program).unwrap(), release.binary);
        assert_eq!(fs::metadata(&program).unwrap().mode() & 0o777, 0o750);
        assert_eq!(files_next_to(&program), 1, "quedan temporales");
        assert_eq!(version_of(&program), format!("dper-stack {version}\n"));
        if through_link {
            assert_eq!(fs::read_link(&link).unwrap(), program);
        }
    }

    for version in [INSTALLED, "0.0.9"] {
        let mut sandbox = sandbox("T-02");
        let program = sandbox.install_copy();
        sandbox.set_release(&Release::runnable(version));
        let before = state(&program);
        let run = sandbox.run(&["update"]);
        assert_eq!(run.code, Some(0), "{}", run.all());
        assert!(run.stdout.contains("No hay ninguna versión más nueva"));
        assert!(run.stdout.contains(INSTALLED));
        assert!(state(&program) == before);
        assert!(
            !sandbox.curl_log().contains("releases/download"),
            "descargó sin motivo"
        );
    }
}

#[test]
fn t03_update_errors() {
    let mut sandbox = sandbox("T-03");
    let program = sandbox.install_copy();
    let before = state(&program);
    let release = Release::runnable("99.0.0");
    let check = |case: &str, path: Option<&Path>, expected: &[&str]| {
        sandbox.record(&format!("## {case}"));
        let mut command = sandbox.command(&["update"]);
        if let Some(path) = path {
            command.env("PATH", path);
        }
        let run = sandbox.run_command(command, &["update"]);
        assert_eq!(run.code, Some(1), "{case}: {}", run.all());
        for text in expected.iter().chain(&[INSTALLED]) {
            assert!(run.stderr.contains(text), "{case}: {}", run.stderr);
        }
        assert!(state(&program) == before, "{case} cambió el programa");
        assert_eq!(files_next_to(&program), 1, "{case} dejó temporales");
    };

    for checksum in [Release::runnable("98.0.0").checksum, String::new()] {
        let mut corrupt = release.clone();
        corrupt.checksum = checksum;
        sandbox.set_release(&corrupt);
        check("suma incorrecta", None, &["la descarga no es válida"]);
    }

    sandbox.set_release(&release);
    let folder = program.parent().unwrap();
    fs::set_permissions(folder, fs::Permissions::from_mode(0o555)).unwrap();
    let path = program.display().to_string();
    check("sin permiso", None, &[&path, "permiso denegado"]);
    fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).unwrap();

    let empty = sandbox.root().join("home");
    check("sin curl", Some(&empty), &["hace falta curl"]);

    for status in ["403", "404", "500"] {
        sandbox.set_release_response(&format!("respond {status} /dev/null"));
        let code = format!("código {status}");
        check(
            "respuesta de error",
            None,
            &["dper94/dper-stack-cli:", &code],
        );
    }

    let expected = [
        "no se pudo obtener la última versión",
        "Could not resolve host",
    ];
    sandbox.set_release_with(&release, OFFLINE, "");
    check("sin red al consultar", None, &expected);
    sandbox.set_release_with(&release, "", OFFLINE);
    check("sin red al descargar", None, &expected);

    for missing in [BINARY_NAME, CHECKSUM_NAME] {
        let mut incomplete = release.clone();
        incomplete.missing = Some(missing);
        sandbox.set_release(&incomplete);
        check("release incompleta", None, &["99.0.0 está incompleta"]);
    }

    for tag in ["nightly", "v1.2", "v1.2.3.4", "1.2.3"] {
        let mut unreadable = release.clone();
        unreadable.tag = tag.to_owned();
        sandbox.set_release(&unreadable);
        check("etiqueta no reconocida", None, &["no se reconoce", tag]);
    }

    sandbox.set_release_response("respond 302 /dev/null \"${url%/latest}\"");
    check("sin releases", None, &["todavía no hay ninguna versión"]);
}

#[test]
fn t04_interruption() {
    let mut script = b"#!/bin/sh\necho 'dper-stack 99.0.0'\nexit 0\n".to_vec();
    script.resize(8 * 1024 * 1024, b'#');
    let release = Release::new("99.0.0", &script);

    for (query, download) in [("exec sleep 30", ""), ("", "exec sleep 30")] {
        let mut sandbox = sandbox("T-04");
        let program = sandbox.install_copy();
        sandbox.set_release_with(&release, query, download);
        let before = state(&program);
        let mut terminal = sandbox.terminal(&["update"]);
        let request = if query.is_empty() {
            "/dper-stack-x86_64-linux"
        } else {
            "latest"
        };
        wait_until(|| sandbox.curl_log().contains(request));
        terminal.send(CTRL_C);
        let end = terminal.finish();
        sandbox.record(&end.text);
        assert_eq!(end.code, 0, "{}", end.text);
        assert!(end.text.contains("No se ha cambiado nada"));
        assert!(!end.text.contains("Error"), "{}", end.text);
        assert!(state(&program) == before);
        assert_eq!(files_next_to(&program), 1);
    }

    for signal in ["INT", "KILL"] {
        let mut kept = 0;
        for delay in [0, 0, 1, 2, 4, 8, 16, 40] {
            let mut sandbox = sandbox("T-04");
            let program = sandbox.install_copy();
            let old = fs::read(&program).unwrap();
            sandbox.set_release(&release);
            let mut child = sandbox
                .command(&["update"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            wait_until(|| files_next_to(&program) > 1 || child.try_wait().unwrap().is_some());
            thread::sleep(Duration::from_millis(delay));
            Command::new("kill")
                .args([&format!("-{signal}"), &child.id().to_string()])
                .status()
                .unwrap();
            let status = child.wait().unwrap();

            let contents = fs::read(&program).unwrap();
            let updated = contents == release.binary;
            assert!(updated || contents == old, "SIG{signal}: programa a medias");
            let expected = if updated { "99.0.0" } else { INSTALLED };
            assert_eq!(version_of(&program), format!("dper-stack {expected}\n"));
            if signal == "INT" {
                assert_eq!(status.code(), Some(0));
                assert_eq!(files_next_to(&program), 1, "quedan temporales");
            }
            kept += usize::from(!updated);
            sandbox.record(&format!(
                "SIG{signal} a los {delay} ms: {status}, queda la {expected}"
            ));
        }
        assert!(kept > 0, "SIG{signal} nunca llegó a tiempo");
    }
}

fn wait_until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !condition() {
        assert!(Instant::now() < deadline, "no ocurrió a tiempo");
    }
}

#[test]
fn t05_command_notice() {
    let notice = format!("Hay una versión nueva: 99.0.0 (tienes la {INSTALLED})");
    let commands: [&[&str]; 2] = [&["list"], &["install", "--all"]];
    let failure = "respond 404 /dev/null";
    for args in commands {
        let mut sandbox = sandbox("T-05");
        let program = sandbox.install_copy();
        let before = state(&program);

        sandbox.set_release(&Release::runnable("99.0.0"));
        let output = sandbox.root().join("salida.txt");
        let end = run_with_terminal_errors(&sandbox, args, &output);
        assert_eq!(end.code, 0, "{}", end.text);
        let last = end.text.trim_end().lines().last().unwrap();
        assert!(last.contains(&notice), "{}", end.text);
        assert!(last.contains("dper-stack update"));
        let stdout = fs::read_to_string(&output).unwrap();
        assert!(!stdout.contains("99.0.0"), "{stdout}");
        if args == ["list"] {
            assert_eq!(stdout, "alfa\nmedia\nzeta\n");
        }

        fs::remove_file(sandbox.root().join("curl.log")).unwrap();
        let run = sandbox.run(args);
        assert_eq!(run.code, Some(0));
        assert!(!run.all().contains("99.0.0"));
        assert!(!sandbox.curl_log().contains("dper-stack-cli"));

        let no_notice = || {
            let end = run_with_terminal_errors(&sandbox, args, &output);
            assert_eq!(end.code, 0, "{}", end.text);
            assert!(!end.text.contains("versión nueva"), "{}", end.text);
            assert!(!end.text.contains("Error"), "{}", end.text);
        };
        for version in [INSTALLED, "0.0.9"] {
            sandbox.set_release(&Release::runnable(version));
            no_notice();
        }
        sandbox.set_release_response(failure);
        let started = Instant::now();
        no_notice();
        let normal = started.elapsed();

        sandbox.set_release_response("exec sleep 30 > /dev/null 2>&1");
        let started = Instant::now();
        no_notice();
        let added = started.elapsed().saturating_sub(normal);
        sandbox.record(&format!("{args:?}: la espera añadió {added:?}"));
        assert!(added < Duration::from_millis(1200), "añadió {added:?}");

        assert!(state(&program) == before, "se actualizó sin pedirlo");
    }

    let sandbox = sandbox("T-05");
    sandbox.set_release(&Release::runnable("99.0.0"));
    let end = sandbox.terminal(&["install", "no-existe"]).finish();
    assert_eq!(end.code, 1);
    assert!(!end.text.contains("versión nueva"), "{}", end.text);
}

fn run_with_terminal_errors(sandbox: &Sandbox, args: &[&str], output: &Path) -> support::Finished {
    let end = sandbox.terminal_redirected(args, output).finish();
    sandbox.record(&format!("$ dper-stack {}\n{}", args.join(" "), end.text));
    end
}

const MENU: [&str; 3] = ["Instalar todas", "Elegir skills", "Salir"];

fn row_of(screen: &str, text: &str) -> usize {
    let mut lines = screen.lines();
    lines
        .position(|line| line.contains(text))
        .unwrap_or_else(|| panic!("falta {text}:\n{screen}"))
}

fn open_menu(sandbox: &Sandbox, variables: &[(&str, &str)]) -> Terminal {
    let terminal = sandbox.terminal_with(&[], variables, (24, 80));
    terminal.wait_for("Enter elegir");
    terminal
}

#[test]
fn t06_menu_notice() {
    let notice = format!("Hay una versión nueva: 99.0.0 (tienes la {INSTALLED})");
    let release = Release::runnable("99.0.0");

    for variables in [&[][..], &[("NO_COLOR", "1")]] {
        let mut sandbox = sandbox("T-06");
        let program = sandbox.install_copy();
        let before = state(&program);
        let gate = sandbox.root().join("responder");
        let wait = format!("while [ ! -e '{}' ]; do sleep 0.02; done", gate.display());
        sandbox.set_release_with(&release, &wait, "");

        let mut terminal = open_menu(&sandbox, variables);
        let elapsed = terminal.started.elapsed();
        assert!(elapsed < Duration::from_millis(500), "tardó {elapsed:?}");
        terminal.send(DOWN);
        let earlier = terminal.wait_for("> Elegir skills");
        assert!(!earlier.contains("versión nueva"));

        terminal.wait_for("DPER STACK");
        fs::write(&gate, "").unwrap();
        let later = terminal.wait_for(&notice);
        sandbox.record(&format!("## {variables:?}\n{later}"));
        assert!(later.contains("  Actualizar a 99.0.0"), "{later}");
        assert!(later.contains("> Elegir skills"), "{later}");
        for option in MENU {
            assert_eq!(row_of(&later, option), row_of(&earlier, option));
        }
        for line in BRAIN.lines() {
            assert!(later.contains(line), "el cerebro no cabe:\n{later}");
        }
        for text in ["DPER", "¿Qué quieres hacer?", "Enter elegir"] {
            row_of(&later, text);
        }
        terminal.choose("Salir");
        assert_eq!(terminal.finish().code, 0);
        assert!(state(&program) == before, "se actualizó sin pedirlo");
    }

    let pending = sandbox("T-06");
    pending.set_release_response("exec sleep 5");
    let mut terminal = open_menu(&pending, &[]);
    terminal.choose("Instalar todas");
    terminal.accept_all_tools();
    assert_eq!(terminal.finish().code, 0);
    assert_eq!(pending.names(".claude/skills").len(), 3);

    let quiet = sandbox("T-06");
    let behaviors: [&dyn Fn(); 3] = [
        &|| quiet.set_release(&Release::runnable(INSTALLED)),
        &|| quiet.set_release(&Release::runnable("0.0.9")),
        &|| quiet.set_release_response(OFFLINE),
    ];
    for prepare in behaviors {
        prepare();
        let mut terminal = open_menu(&quiet, &[("NO_COLOR", "1")]);
        let before = terminal.screen();
        wait_until(|| quiet.curl_log().contains("latest"));
        thread::sleep(Duration::from_millis(300));
        assert_eq!(terminal.screen(), before);
        assert!(!before.contains("Actualizar") && !before.contains("Error"));
        terminal.send(ESC);
        assert_eq!(terminal.finish().code, 0);
        fs::remove_file(quiet.root().join("curl.log")).unwrap();
    }
}

#[test]
fn t07_update_from_menu() {
    let mut sandbox = sandbox("T-07");
    let program = sandbox.install_copy();
    let release = Release::runnable("99.0.0");
    sandbox.set_release(&release);

    let mut terminal = open_menu(&sandbox, &[]);
    terminal.wait_for("Actualizar a 99.0.0");
    terminal.choose("Actualizar a 99.0.0");
    let end = terminal.finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0, "{}", end.text);
    assert!(end.text.contains(&format!("de la {INSTALLED} a la 99.0.0")));
    assert!(end.text.contains("Vuelve a abrirlo"));
    assert!(fs::read(&program).unwrap() == release.binary);
    assert_eq!(sandbox.run(&["--version"]).stdout, "dper-stack 99.0.0\n");
    assert!(sandbox.snapshot().is_empty(), "tocó el proyecto");
}
