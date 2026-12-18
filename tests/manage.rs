//! Skills ya instaladas: avisos, actualización y eliminación.

mod support;

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use support::{
    AGENTS, CLAUDE, CTRL_C, DOWN, ENTER, ESC, LEFT, Locked, Origin, RIGHT, Release, Run, Sandbox,
    Terminal, read_files,
};

const TOKEN: &str = "ghp_tokenficticio1234567890";
const FOREIGN: &str = "# Una skill de otra persona\n";
const FOLDERS: [&str; 2] = [CLAUDE, AGENTS];

/// Versión del origen posterior a `Origin::sample`: cambian «alfa» y «media», y hay una nueva.
fn newer_origin() -> Origin {
    Origin::sample()
        .file("alfa/SKILL.md", "# Alfa 2\n")
        .file("media/extra.md", "Archivo nuevo\n")
        .file("nueva/SKILL.md", "# Nueva\n")
}

/// Proyecto con las skills de `Origin::sample` en ambas carpetas y una ajena en cada una.
fn installed(task: &str) -> Sandbox {
    let sandbox = only_foreign(task);
    let run = sandbox.run(&["install", "--all"]);
    assert_eq!(run.code, Some(0), "{}", run.all());
    sandbox
}

fn only_foreign(task: &str) -> Sandbox {
    let sandbox = Sandbox::for_spec("003", task, &Origin::sample());
    for folder in FOLDERS {
        sandbox.write(&format!("{folder}/ajena/SKILL.md"), FOREIGN);
    }
    sandbox
}

fn assert_foreign_intact(sandbox: &Sandbox) {
    for folder in FOLDERS {
        let files = read_files(&sandbox.project().join(folder).join("ajena"));
        assert_eq!(files.len(), 1);
        assert_eq!(files[Path::new("SKILL.md")], FOREIGN.as_bytes());
    }
}

fn remove_folder(sandbox: &Sandbox, path: &str) {
    fs::remove_dir_all(sandbox.project().join(path)).unwrap();
}

fn run_with_token(sandbox: &Sandbox, args: &[&str]) -> Run {
    let mut command = sandbox.command(args);
    command.env("GH_TOKEN", TOKEN).env("GH_DEBUG", "api");
    let run = sandbox.run_command(command, args);
    assert!(!run.all().contains(TOKEN));
    for contents in read_files(sandbox.root()).into_values() {
        assert!(!String::from_utf8_lossy(&contents).contains(TOKEN));
    }
    run
}

#[test]
fn t01_update_skills() {
    let (old, new) = (Origin::sample(), newer_origin());

    // Todas: «media» solo está en una carpeta y «zeta» solo difiere en otra.
    let sandbox = installed("T-01");
    remove_folder(&sandbox, ".agents/skills/media");
    sandbox.write(".claude/skills/zeta/sobra.md", "mi edición");
    sandbox.set_origin(&new);
    let run = run_with_token(&sandbox, &["update", "--skills", "--yes"]);
    assert_eq!(run.code, Some(0), "{}", run.all());
    assert_eq!(run.stdout.matches("actualizada ").count(), 4);
    assert_eq!(run.stdout.matches("nueva         nueva").count(), 2);
    for folder in FOLDERS {
        assert!(run.stdout.contains(folder));
        sandbox.assert_installed(folder, "alfa", &new);
        sandbox.assert_installed(folder, "zeta", &new);
        sandbox.assert_installed(folder, "nueva", &new);
    }
    sandbox.assert_installed(CLAUDE, "media", &new);
    assert_eq!(
        sandbox.names(CLAUDE),
        ["ajena", "alfa", "media", "nueva", "zeta"]
    );
    assert_eq!(sandbox.names(AGENTS), ["ajena", "alfa", "nueva", "zeta"]);
    assert_eq!(sandbox.names(".claude"), ["skills"], "dejó otros archivos");
    assert_eq!(sandbox.names(".agents"), ["skills"], "dejó otros archivos");
    assert_eq!(sandbox.names(""), [".agents", ".claude"]);

    // Al día: no hace falta --yes y no cambia nada.
    let before = sandbox.snapshot();
    for args in [&["update", "--skills"][..], &["update", "--skills", "alfa"]] {
        let run = sandbox.run(args);
        assert_eq!(run.code, Some(0), "{}", run.all());
        assert!(run.stdout.contains("ya están al día"));
    }
    assert!(sandbox.snapshot() == before);
    assert_foreign_intact(&sandbox);

    // Por nombre: «zeta» ya está al día y «media» no se ha pedido.
    let sandbox = installed("T-01");
    sandbox.set_origin(&new);
    let run = sandbox.run(&["update", "--skills", "--yes", "alfa", "zeta"]);
    assert_eq!(run.code, Some(0), "{}", run.all());
    assert_eq!(run.stdout.matches("actualizada ").count(), 2);
    for folder in FOLDERS {
        sandbox.assert_installed(folder, "alfa", &new);
        sandbox.assert_installed(folder, "media", &old);
    }

    // Una nueva por su nombre, en un proyecto que solo usa una carpeta.
    let sandbox = only_foreign("T-01");
    let run = sandbox.run(&["install", "alfa", "--tools", "claude"]);
    assert_eq!(run.code, Some(0));
    let run = sandbox.run(&["update", "--skills", "--yes", "media"]);
    assert_eq!(run.code, Some(0), "{}", run.all());
    assert_eq!(sandbox.names(CLAUDE), ["ajena", "alfa", "media"]);
    assert_eq!(sandbox.names(AGENTS), ["ajena"]);

    // `update` solo se ocupa del programa.
    let before = sandbox.snapshot();
    let run = sandbox.run(&["update"]);
    assert_eq!(run.code, Some(0), "{}", run.all());
    assert!(run.stdout.contains("No hay ninguna versión más nueva"));
    assert!(sandbox.snapshot() == before);

    for sandbox in [only_foreign("T-01"), Sandbox::for_spec("003", "T-01", &old)] {
        let before = sandbox.snapshot();
        let run = sandbox.run(&["update", "--skills"]);
        assert_eq!(run.code, Some(0), "{}", run.all());
        assert!(run.stdout.contains("no tiene ninguna skill de dper-stack"));
        assert!(sandbox.snapshot() == before);
    }
}

#[test]
fn t02_remove_skills() {
    // Por nombre, en una y en dos carpetas.
    let sandbox = installed("T-02");
    remove_folder(&sandbox, ".claude/skills/media");
    let run = run_with_token(&sandbox, &["remove", "--yes", "media", "zeta"]);
    assert_eq!(run.code, Some(0), "{}", run.all());
    assert_eq!(run.stdout.matches("eliminada ").count(), 3);
    for folder in FOLDERS {
        assert!(run.stdout.contains(folder));
        assert_eq!(sandbox.names(folder), ["ajena", "alfa"]);
        sandbox.assert_installed(folder, "alfa", &Origin::sample());
    }

    // Todas, también las editadas.
    let sandbox = installed("T-02");
    sandbox.write(".claude/skills/alfa/SKILL.md", "mi edición");
    let run = sandbox.run(&["remove", "--all", "--yes"]);
    assert_eq!(run.code, Some(0), "{}", run.all());
    assert_eq!(run.stdout.matches("eliminada ").count(), 6);
    assert!(run.stdout.contains("Listo"));
    for folder in FOLDERS {
        assert_eq!(sandbox.names(folder), ["ajena"]);
    }
    for base in [".claude", ".agents"] {
        assert_eq!(sandbox.names(base), ["skills"], "dejó otros archivos");
    }
    assert_foreign_intact(&sandbox);

    // Ya no queda ninguna propia.
    let before = sandbox.snapshot();
    let run = sandbox.run(&["remove", "--all"]);
    assert_eq!(run.code, Some(0), "{}", run.all());
    assert!(run.stdout.contains("no tiene ninguna skill de dper-stack"));
    assert!(sandbox.snapshot() == before);

    // Las carpetas se conservan aunque queden vacías.
    let sandbox = Sandbox::for_spec("003", "T-02", &Origin::sample());
    assert_eq!(sandbox.run(&["install", "--all"]).code, Some(0));
    assert_eq!(sandbox.run(&["remove", "--all", "--yes"]).code, Some(0));
    for folder in FOLDERS {
        assert!(sandbox.exists(folder) && sandbox.names(folder).is_empty());
    }
}

#[test]
fn t03_rejected_orders() {
    let sandbox = installed("T-03");
    sandbox.set_origin(&newer_origin());
    let before = sandbox.snapshot();
    let check = |case: &str, args: &[&str], expected: &[&str]| {
        sandbox.record(&format!("## {case}"));
        let run = sandbox.run(args);
        assert_eq!(run.code, Some(1), "{case}: {}", run.all());
        for text in expected {
            assert!(run.stderr.contains(text), "{case}: {}", run.stderr);
        }
        assert!(sandbox.snapshot() == before, "{case} cambió el proyecto");
    };

    let paths = [".claude/skills/alfa", ".agents/skills/alfa", "--yes"];
    check("sin --yes", &["update", "--skills"], &paths);
    check("sin --yes", &["remove", "alfa"], &paths);

    // «nueva» existe en el origen, pero no está instalada.
    for (name, available) in [
        ("no-existe", "alfa, media"),
        ("ajena", "alfa, media"),
        ("nueva", "alfa, media, zeta"),
    ] {
        for order in [&["update", "--skills"][..], &["remove"]] {
            // Actualizar sí admite una skill que todavía no está en el proyecto.
            if name == "nueva" && order[0] == "update" {
                continue;
            }
            let args = [order, &["--yes", "alfa", name]].concat();
            check(name, &args, &[&format!("proyecto: {name}."), available]);
        }
    }

    check("sin selección", &["remove"], &["--all", "Uso:"]);
    check("ambas", &["remove", "--all", "alfa"], &["no ambos", "Uso:"]);
    check("sin --skills", &["update", "alfa"], &["falta --skills"]);
    check("sin --skills", &["update", "--yes"], &["falta --skills"]);
    check(
        "opción",
        &["remove", "--tools", "claude"],
        &["«--tools» no existe"],
    );

    let orders: [&[&str]; 2] = [
        &["update", "--skills", "--yes"],
        &["remove", "--all", "--yes"],
    ];
    for args in orders {
        for (behavior, expected) in [
            ("exit 4", "gh auth login"),
            (
                "echo 'gh: Bad credentials (HTTP 401)' >&2; exit 1",
                "gh auth login",
            ),
            (
                "echo 'gh: Not Found (HTTP 404)' >&2; exit 1",
                "no puede acceder a dper94/dper-stack",
            ),
            (
                "echo 'dial tcp: refused' >&2; exit 1",
                "no se pudieron descargar",
            ),
        ] {
            sandbox.set_gh(behavior);
            check(behavior, args, &[expected]);
        }
        let tarball = newer_origin().tarball();
        sandbox.set_tarball(&tarball[..tarball.len() / 2]);
        check("descarga cortada", args, &["no se pudieron descargar"]);

        let mut command = sandbox.command(args);
        command.env("PATH", sandbox.root().join("home"));
        let run = sandbox.run_command(command, args);
        assert_eq!(run.code, Some(1));
        assert!(run.stderr.contains("hace falta GitHub CLI"));
        assert!(sandbox.snapshot() == before);
    }

    // Un enlace o un archivo donde debería haber una carpeta.
    for path in [".claude", ".agents/skills", ".claude/skills/alfa"] {
        for is_link in [true, false] {
            let sandbox = installed("T-03");
            let full = sandbox.project().join(path);
            let outside = sandbox.root().join("fuera");
            fs::rename(&full, &outside).unwrap();
            if is_link {
                symlink(&outside, &full).unwrap();
            } else {
                fs::write(&full, "soy un archivo").unwrap();
            }
            sandbox.set_origin(&newer_origin());
            let before = (sandbox.snapshot(), support::snapshot(&outside));
            for args in orders {
                let run = sandbox.run(args);
                assert_eq!(run.code, Some(1), "{}", run.all());
                assert!(run.stderr.contains(&full.display().to_string()));
                assert!((sandbox.snapshot(), support::snapshot(&outside)) == before);
            }
            // Si está en una skill no elegida, no impide trabajar con las demás.
            if path.ends_with("alfa") {
                for args in [
                    &["update", "--skills", "--yes", "media"][..],
                    &["remove", "--yes", "media"],
                ] {
                    let run = sandbox.run(args);
                    assert_eq!(run.code, Some(0), "{}", run.all());
                }
                assert!(full.symlink_metadata().is_ok());
                assert!(support::snapshot(&outside) == before.1);
            }
        }
    }
}

/// Ejecuta `list` con la salida de error en una terminal y la estándar en un archivo.
fn list_in_terminal(sandbox: &Sandbox) -> (String, String) {
    let output = sandbox.root().join("salida.txt");
    let end = sandbox.terminal_redirected(&["list"], &output).finish();
    sandbox.record(&format!("$ dper-stack list\n{}", end.text));
    assert_eq!(end.code, 0, "{}", end.text);
    (end.text, fs::read_to_string(output).unwrap())
}

#[test]
fn t04_list_notice() {
    let sandbox = installed("T-04");
    let (text, _) = list_in_terminal(&sandbox);
    assert!(!text.contains("distinta"), "{text}");

    // «alfa» difiere en ambas carpetas y cuenta una vez.
    sandbox.set_origin(&newer_origin());
    fs::remove_file(sandbox.root().join("gh.log")).unwrap();
    let (text, stdout) = list_in_terminal(&sandbox);
    let last = text.trim_end().lines().last().unwrap();
    assert!(last.contains("Hay 3 skills nuevas o distintas"), "{text}");
    assert!(last.contains("dper-stack update --skills"), "{text}");
    assert_eq!(stdout, "alfa\nmedia\nnueva\nzeta\n");
    assert_eq!(sandbox.gh_log().matches("tarball").count(), 1);

    let run = sandbox.run(&["list"]);
    assert_eq!(run.code, Some(0));
    assert!(!run.all().contains("distinta"), "avisó sin terminal");

    sandbox.set_release(&Release::runnable("99.0.0"));
    let (text, _) = list_in_terminal(&sandbox);
    assert!(text.contains("3 skills nuevas o distintas") && text.contains("versión nueva: 99.0.0"));

    let run = sandbox.run(&["update", "--skills", "--yes", "alfa", "media"]);
    assert_eq!(run.code, Some(0));
    let (text, _) = list_in_terminal(&sandbox);
    assert!(text.contains("Hay 1 skill nueva o distinta"), "{text}");

    // La comparación falla: ni aviso ni error.
    let path = sandbox.project().join(CLAUDE).join("zeta");
    fs::rename(&path, sandbox.root().join("fuera")).unwrap();
    symlink(sandbox.root().join("fuera"), &path).unwrap();
    let (text, _) = list_in_terminal(&sandbox);
    assert!(
        !text.contains("distinta") && !text.contains("Error"),
        "{text}"
    );
    assert_foreign_intact(&sandbox);

    let empty = Sandbox::for_spec("003", "T-04", &Origin::sample());
    let (text, _) = list_in_terminal(&empty);
    assert!(!text.contains("distinta"), "{text}");
}

fn open_menu(sandbox: &Sandbox, variables: &[(&str, &str)]) -> Terminal {
    let terminal = sandbox.terminal_with(&[], variables, (24, 80));
    terminal.wait_for("Enter elegir");
    terminal
}

/// Opciones del menú principal, en orden y sin el marcador de selección.
fn options(screen: &str) -> Vec<String> {
    screen
        .lines()
        .skip_while(|line| !line.contains("¿Qué quieres hacer?"))
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .map(|line| line[2..].trim().to_owned())
        .collect()
}

/// Hace que `file` espere a que exista `gate` antes de responder.
fn hold(sandbox: &Sandbox, file: &str, gate: &str) {
    let path = sandbox.root().join(file);
    let behavior = fs::read_to_string(&path).unwrap();
    let gate = sandbox.root().join(gate);
    let wait = format!("while [ ! -e '{}' ]; do sleep 0.02; done", gate.display());
    fs::write(path, format!("{wait}\n{behavior}")).unwrap();
}

#[test]
fn t05_menu_options() {
    let brain = include_str!("../assets/brain.txt");
    let spec = include_str!("../specs/003-gestionar-skills-instaladas/spec.md");
    assert_eq!(brain.lines().count(), 14);
    assert!(spec.contains(brain), "no es el dibujo del spec");

    for (first, variables) in [
        ("skills", &[][..]),
        ("version", &[]),
        ("skills", &[("NO_COLOR", "1")]),
        ("version", &[("NO_COLOR", "1")]),
    ] {
        let sandbox = installed("T-05");
        sandbox.set_origin(&newer_origin());
        sandbox.set_release(&Release::runnable("99.0.0"));
        hold(&sandbox, "gh-skills.sh", "skills");
        hold(&sandbox, "gh-cli.sh", "version");
        let before = sandbox.snapshot();

        let mut terminal = open_menu(&sandbox, variables);
        let elapsed = terminal.started.elapsed();
        assert!(elapsed < Duration::from_millis(500), "tardó {elapsed:?}");
        let screen = terminal.screen();
        let initial = [
            "Instalar todas",
            "Elegir skills",
            "Eliminar skills",
            "Salir",
        ];
        assert_eq!(options(&screen), initial);
        terminal.send(DOWN);
        terminal.wait_for("> Elegir skills");

        // Las respuestas llegan de una en una, sin pulsar nada.
        let mut expected = initial.map(str::to_owned).to_vec();
        let second = if first == "skills" {
            "version"
        } else {
            "skills"
        };
        for answer in [first, second] {
            fs::write(sandbox.root().join(answer), "").unwrap();
            let option = if answer == "skills" {
                "Actualizar skills (3)"
            } else {
                "Actualizar a 99.0.0"
            };
            let screen = terminal.wait_for(option);
            let position = usize::from(answer == "skills" && first == "version");
            expected.insert(position, option.to_owned());
            assert_eq!(options(&screen), expected);
            assert!(screen.contains("> Elegir skills"), "{screen}");
        }
        terminal.wait_for("DPER STACK");
        let screen = terminal.screen();
        sandbox.record(&format!("## primero {first}, {variables:?}\n{screen}"));
        for line in brain.lines() {
            assert!(screen.contains(line), "el cerebro no cabe:\n{screen}");
        }
        assert!(screen.contains("Hay una versión nueva: 99.0.0"));
        assert!(screen.contains("Enter elegir"), "no cabe la ayuda");
        terminal.send(ESC);
        assert_eq!(terminal.finish().code, 0);
        assert!(sandbox.snapshot() == before);
    }

    // Se puede elegir con la comparación en curso.
    let sandbox = installed("T-05");
    hold(&sandbox, "gh-skills.sh", "nunca");
    let mut terminal = open_menu(&sandbox, &[]);
    terminal.choose("Salir");
    assert_eq!(terminal.finish().code, 0);
    fs::write(sandbox.root().join("nunca"), "").unwrap();

    // Al día, o con la comparación fallida, no hay nada que actualizar ni ningún error.
    for behavior in [None, Some("echo 'dial tcp: refused' >&2; exit 1")] {
        let sandbox = installed("T-05");
        if let Some(behavior) = behavior {
            sandbox.set_gh(behavior);
        }
        fs::remove_file(sandbox.root().join("gh.log")).unwrap();
        assert_menu_stays(&sandbox, 4, true);
    }

    // Sin ninguna carpeta de skill no se ofrece eliminar ni se descarga nada.
    let sandbox = Sandbox::for_spec("003", "T-05", &Origin::sample());
    assert_menu_stays(&sandbox, 3, false);
}

fn assert_menu_stays(sandbox: &Sandbox, count: usize, downloads: bool) {
    let mut terminal = open_menu(sandbox, &[("NO_COLOR", "1")]);
    let before = terminal.screen();
    assert_eq!(options(&before).len(), count, "{before}");
    thread::sleep(Duration::from_millis(400));
    assert_eq!(terminal.screen(), before);
    assert!(!before.contains("Error"));
    assert_eq!(sandbox.gh_log().contains("tarball"), downloads);
    terminal.send(ESC);
    assert_eq!(terminal.finish().code, 0);
}

#[test]
fn t06_update_from_menu() {
    let (old, new) = (Origin::sample(), newer_origin());
    let start = || {
        let sandbox = installed("T-06");
        sandbox.set_origin(&new);
        let mut terminal = open_menu(&sandbox, &[]);
        terminal.wait_for("Actualizar skills (3)");
        terminal.choose("Actualizar skills (3)");
        let list = terminal.wait_until("la lista", |screen| {
            screen.contains("¿Qué skills quieres actualizar?") && screen.contains("[x] media")
        });
        assert!(
            list.contains("[x] alfa") && !list.contains("zeta"),
            "{list}"
        );
        assert!(list.contains("[x] nueva (nueva)"), "{list}");
        assert!(
            !list.contains("ajena") && !list.contains("media (nueva)"),
            "{list}"
        );
        (sandbox, terminal)
    };

    // Sin ninguna marcada no continúa. Después, solo «alfa».
    let (sandbox, mut terminal) = start();
    terminal.send(LEFT);
    terminal.wait_until("ninguna marcada", |screen| !screen.contains("[x]"));
    terminal.send(ENTER);
    terminal.wait_for("Marca al menos una skill");
    terminal.toggle("alfa");
    terminal.toggle("nueva");
    terminal.send(ENTER);
    let question = terminal.wait_until("la pregunta", |screen| {
        screen.contains("¿Las actualizo?") && screen.contains("Cancelar")
    });
    sandbox.record(&question);
    assert!(question.contains("Se perderán los cambios"), "{question}");
    for folder in FOLDERS {
        assert!(question.contains(&format!("{folder}/alfa\n")));
        assert!(question.contains(&format!("{folder}/nueva (nueva)")));
        assert!(!question.contains(&format!("{folder}/media")));
    }
    terminal.choose("Actualizar");
    let end = terminal.finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0, "{}", end.text);
    for folder in FOLDERS {
        sandbox.assert_installed(folder, "alfa", &new);
        sandbox.assert_installed(folder, "media", &old);
    }
    assert_foreign_intact(&sandbox);

    // Cancelar en la lista, o rechazar y cancelar en la pregunta, no cambia nada.
    for (in_list, key) in [
        (true, ESC),
        (true, CTRL_C),
        (false, ESC),
        (false, "Cancelar"),
    ] {
        let (sandbox, mut terminal) = start();
        let before = sandbox.snapshot();
        if !in_list {
            terminal.send(ENTER);
            terminal.wait_until("la pregunta", |screen| {
                screen.contains("¿Las actualizo?") && screen.contains("Cancelar")
            });
        }
        if key == "Cancelar" {
            terminal.choose(key);
        } else {
            terminal.send(key);
        }
        assert_cancelled(&sandbox, terminal, &before);
    }

    // El comando hace la misma pregunta, una sola vez.
    let sandbox = installed("T-06");
    sandbox.set_origin(&new);
    let mut terminal = sandbox.terminal(&["update", "--skills"]);
    terminal.wait_until("la pregunta", |screen| {
        screen.contains("¿Las actualizo?") && screen.contains("Cancelar")
    });
    terminal.choose("Actualizar");
    assert_eq!(terminal.finish().code, 0);
    sandbox.assert_installed(CLAUDE, "media", &new);
}

fn assert_cancelled(
    sandbox: &Sandbox,
    terminal: Terminal,
    before: &std::collections::BTreeMap<std::path::PathBuf, String>,
) {
    let end = terminal.finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0, "{}", end.text);
    assert!(end.text.contains("No se ha cambiado nada"), "{}", end.text);
    assert!(sandbox.snapshot() == *before);
}

#[test]
fn t07_remove_from_menu() {
    let start = |sandbox: &Sandbox| {
        let mut terminal = open_menu(sandbox, &[]);
        terminal.choose("Eliminar skills");
        let list = terminal.wait_until("la lista", |screen| {
            screen.contains("¿Qué skills quieres eliminar?") && screen.contains("[ ] zeta")
        });
        assert!(list.contains("[ ] alfa") && list.contains("[ ] media"));
        assert!(!list.contains("[x]") && !list.contains("ajena"), "{list}");
        terminal
    };
    let wait_question = |terminal: &Terminal| {
        terminal.wait_until("la pregunta", |screen| {
            screen.contains("¿Las elimino?") && screen.contains("  Eliminar")
        })
    };

    // Sin ninguna marcada no continúa. Después, «alfa» y «zeta», una de ellas editada.
    let sandbox = installed("T-07");
    sandbox.write(".claude/skills/alfa/SKILL.md", "mi edición");
    let mut terminal = start(&sandbox);
    terminal.send(ENTER);
    terminal.wait_for("Marca al menos una skill");
    terminal.toggle("alfa");
    terminal.toggle("zeta");
    terminal.send(ENTER);
    let question = wait_question(&terminal);
    sandbox.record(&question);
    assert!(question.contains("> Cancelar"), "{question}");
    assert_eq!(question.matches("puede tener cambios tuyos").count(), 1);
    let line = |path: &str| {
        question
            .lines()
            .find(|l| l.contains(path))
            .unwrap()
            .to_owned()
    };
    assert!(line(".claude/skills/alfa").contains("(distinta"));
    assert!(!line(".agents/skills/alfa").contains("(distinta"));
    line(".claude/skills/zeta");
    assert!(!question.contains("skills/media"));
    terminal.choose("Eliminar");
    let end = terminal.finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0, "{}", end.text);
    for folder in FOLDERS {
        assert_eq!(sandbox.names(folder), ["ajena", "media"]);
    }

    // Todas con una tecla.
    let sandbox = installed("T-07");
    let mut terminal = start(&sandbox);
    terminal.send(RIGHT);
    terminal.wait_until("todas marcadas", |screen| {
        screen.matches("[x]").count() == 3
    });
    terminal.send(ENTER);
    wait_question(&terminal);
    terminal.choose("Eliminar");
    assert_eq!(terminal.finish().code, 0);
    for folder in FOLDERS {
        assert_eq!(sandbox.names(folder), ["ajena"]);
    }
    assert_foreign_intact(&sandbox);

    // Un Enter en la pregunta, Esc o Ctrl+C no borran nada.
    for (in_list, key) in [(true, ESC), (false, ENTER), (false, ESC), (false, CTRL_C)] {
        let sandbox = installed("T-07");
        let before = sandbox.snapshot();
        let mut terminal = start(&sandbox);
        if !in_list {
            terminal.toggle("alfa");
            terminal.send(ENTER);
            wait_question(&terminal);
        }
        terminal.send(key);
        assert_cancelled(&sandbox, terminal, &before);
    }

    // Solo hay skills ajenas.
    let sandbox = only_foreign("T-07");
    let mut terminal = open_menu(&sandbox, &[]);
    terminal.choose("Eliminar skills");
    let end = terminal.finish();
    assert_eq!(end.code, 0, "{}", end.text);
    assert!(end.text.contains("no tiene ninguna skill de dper-stack"));
    assert_foreign_intact(&sandbox);

    // El comando hace la misma pregunta.
    let sandbox = installed("T-07");
    let mut terminal = sandbox.terminal(&["remove", "media"]);
    wait_question(&terminal);
    terminal.choose("Eliminar");
    assert_eq!(terminal.finish().code, 0);
    for folder in FOLDERS {
        assert_eq!(sandbox.names(folder), ["ajena", "alfa", "zeta"]);
    }
}

#[test]
fn t08_partial_failure() {
    let (old, new) = (Origin::sample(), newer_origin());
    // Al actualizar también se instala «nueva» en cada carpeta.
    for (args, done, per_folder) in [
        (&["update", "--skills", "--yes"][..], "actualizada ", 3),
        (&["remove", "--yes", "alfa", "media"], "eliminada ", 2),
    ] {
        let sandbox = installed("T-08");
        sandbox.set_origin(&new);

        // No se puede ni preparar el cambio: no se toca ninguna carpeta.
        let skills = || FOLDERS.map(|folder| support::snapshot(&sandbox.project().join(folder)));
        let before = skills();
        let locked = Locked::new(&sandbox.project().join(".agents"));
        let run = sandbox.run(args);
        drop(locked);
        assert_eq!(run.code, Some(1), "{}", run.all());
        assert!(run.stdout.contains("permiso denegado"));
        assert_eq!(run.stdout.matches("pendiente ").count(), per_folder * 2 - 1);
        assert!(skills() == before);
        sandbox.assert_no_staging();

        // Se puede en una carpeta, pero no en la otra.
        let locked = Locked::new(&sandbox.project().join(CLAUDE));
        let run = sandbox.run(args);
        drop(locked);
        assert_eq!(run.code, Some(1), "{}", run.all());
        assert_eq!(run.stdout.matches(done).count(), 2, "{}", run.stdout);
        assert_eq!(run.stdout.matches("permiso denegado").count(), per_folder);
        assert!(run.stderr.contains("no se completó"));
        for name in ["alfa", "media"] {
            sandbox.assert_installed(CLAUDE, name, &old);
            if args[0] == "update" {
                sandbox.assert_installed(AGENTS, name, &new);
            } else {
                assert!(!sandbox.exists(&format!("{AGENTS}/{name}")));
            }
        }
        sandbox.assert_no_staging();
        assert_foreign_intact(&sandbox);
    }
}

#[test]
fn t09_interruption() {
    const SKILLS: usize = 1500;
    let origin = |text: &str| {
        (0..SKILLS).fold(Origin::default(), |origin, skill| {
            let folder = format!("skill-{skill:04}");
            origin
                .file(&format!("{folder}/SKILL.md"), text)
                .file(&format!("{folder}/docs/guia.md"), text)
        })
    };
    let (old, new) = (origin("anterior\n"), origin("nueva\n"));
    let both = |text: &str| BTreeSet::from([text.as_bytes().to_vec()]);

    for removing in [false, true] {
        let args: &[&str] = if removing {
            &["remove", "--all", "--yes"]
        } else {
            &["update", "--skills", "--yes"]
        };
        for signal in ["INT", "KILL"] {
            let mut halfway = 0;
            for delay in [0, 0, 1, 2, 4] {
                let sandbox = Sandbox::for_spec("003", "T-09", &old);
                let mut setup = sandbox.command(&["install", "--all"]);
                assert!(setup.output().unwrap().status.success());
                sandbox.write(".claude/skills/ajena/SKILL.md", FOREIGN);
                sandbox.set_origin(&new);

                // Con una tubería llena, el programa se bloquearía.
                let output = sandbox.root().join("salida.txt");
                let mut child = sandbox
                    .command(args)
                    .stdout(fs::File::create(&output).unwrap())
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap();
                let first = sandbox.project().join(".claude/skills/skill-0000/SKILL.md");
                let deadline = Instant::now() + Duration::from_secs(20);
                let started = || match fs::read_to_string(&first) {
                    Ok(text) => text == "nueva\n",
                    Err(_) => removing,
                };
                while !started() && child.try_wait().unwrap().is_none() {
                    assert!(Instant::now() < deadline, "no empezó");
                }
                thread::sleep(Duration::from_millis(delay));
                Command::new("kill")
                    .args([&format!("-{signal}"), &child.id().to_string()])
                    .status()
                    .unwrap();
                let status = child.wait().unwrap();
                let output = fs::read_to_string(output).unwrap();

                let mut changed = 0;
                for folder in FOLDERS {
                    for skill in 0..SKILLS {
                        let path = sandbox.project().join(folder);
                        let path = path.join(format!("skill-{skill:04}"));
                        if !path.exists() {
                            assert!(removing, "falta {}", path.display());
                            changed += 1;
                            continue;
                        }
                        let files = read_files(&path);
                        assert_eq!(files.len(), 2, "a medias: {}", path.display());
                        let contents: BTreeSet<_> = files.into_values().collect();
                        if contents == both("nueva\n") {
                            assert!(!removing);
                            changed += 1;
                        } else {
                            assert!(contents == both("anterior\n"), "{}", path.display());
                        }
                    }
                }
                let is_halfway = 0 < changed && changed < SKILLS * 2;
                halfway += usize::from(is_halfway);
                if signal == "INT" {
                    sandbox.assert_no_staging();
                    let pending = output.matches("pendiente ").count();
                    assert_eq!(pending, SKILLS * 2 - changed);
                    assert_eq!(status.code(), Some(i32::from(is_halfway)));
                }
                let foreign = sandbox.project().join(".claude/skills/ajena/SKILL.md");
                assert_eq!(fs::read_to_string(foreign).unwrap(), FOREIGN);
                sandbox.record(&format!(
                    "{} con SIG{signal} a los {delay} ms: {changed} de {}, {status}",
                    args[0],
                    SKILLS * 2
                ));
            }
            assert!(halfway > 0, "{args:?}: SIG{signal} nunca llegó a medias");
        }
    }
}
