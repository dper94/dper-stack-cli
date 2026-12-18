mod support;

use std::fs;
use std::time::Duration;

use support::{AGENTS, CLAUDE, CTRL_C, ENTER, ESC, Origin, Sandbox, Terminal};

const BRAIN: &str = include_str!("../assets/brain.txt");
const ALL: [&str; 3] = ["alfa", "media", "zeta"];

fn open_menu(sandbox: &Sandbox) -> Terminal {
    let terminal = sandbox.terminal(&[]);
    terminal.wait_for("Enter elegir");
    terminal
}

#[test]
fn t08_install_all() {
    let origin = Origin::sample();
    let sandbox = Sandbox::new("T-08", &origin);
    let tarball = sandbox.root().join("origin.tar.gz");
    sandbox.set_gh(&format!("sleep 5; cat '{}'", tarball.display()));

    let mut terminal = open_menu(&sandbox);
    let elapsed = terminal.started.elapsed();
    let screen = terminal.screen();
    sandbox.record(&format!("Menú visible en {elapsed:?}\n{screen}"));
    assert!(elapsed < Duration::from_millis(500), "tardó {elapsed:?}");
    assert!(BRAIN.is_ascii());
    for line in BRAIN.lines() {
        assert!(screen.contains(line), "falta parte del cerebro:\n{screen}");
    }
    assert!(screen.contains("Instalar todas") && screen.contains("Salir"));
    assert_eq!(sandbox.gh_log(), "", "usó la red antes de elegir");

    terminal.choose("Instalar todas");
    let screen = terminal.wait_for("¿Para qué herramientas?");
    sandbox.record(&screen);
    for line in [
        "[x] claude       .claude/skills",
        "[x] codex        .agents/skills",
        "[x] antigravity  .agents/skills",
        "[x] opencode     .agents/skills",
    ] {
        assert!(screen.contains(line), "{screen}");
    }
    terminal.send(ENTER);
    let end = terminal.finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0);
    let project = format!("Proyecto: {}", sandbox.project().display());
    assert!(end.text.contains(&project), "{}", end.text);
    for folder in [CLAUDE, AGENTS] {
        assert_eq!(sandbox.names(folder), ALL);
        for name in ALL {
            sandbox.assert_installed(folder, name, &origin);
        }
    }

    let sandbox = Sandbox::new("T-08", &origin);
    let mut terminal = open_menu(&sandbox);
    terminal.choose("Salir");
    assert_eq!(terminal.finish().code, 0);
    assert!(sandbox.snapshot().is_empty());

    let run = sandbox.run(&[]);
    assert_eq!(run.code, Some(1));
    assert!(run.stderr.contains("dper-stack install"));
    assert!(sandbox.snapshot().is_empty());
}

#[test]
fn t09_choose_skills() {
    let origin = Origin::sample();
    let sandbox = Sandbox::new("T-09", &origin);
    let mut terminal = open_menu(&sandbox);
    let screen = terminal.screen();
    for text in ["Instalar todas", "Elegir skills", "Salir"] {
        assert!(screen.contains(text), "{screen}");
    }
    assert!(screen.contains(BRAIN.lines().next().unwrap()));

    terminal.choose("Elegir skills");
    let screen = terminal.wait_for("¿Qué skills quieres instalar?");
    sandbox.record(&screen);
    let positions = ALL.map(|name| screen.find(&format!("[ ] {name}")).expect(name));
    assert!(positions.is_sorted(), "{screen}");

    terminal.send(ENTER);
    sandbox.record(&terminal.wait_for("Marca al menos una skill"));
    terminal.toggle("zeta");
    terminal.send(ENTER);

    terminal.wait_for("¿Para qué herramientas?");
    for tool in ["claude", "codex", "antigravity", "opencode"] {
        terminal.toggle(tool);
    }
    terminal.send(ENTER);
    sandbox.record(&terminal.wait_for("Marca al menos una herramienta"));
    terminal.toggle("opencode");
    terminal.send(ENTER);
    let end = terminal.finish();
    sandbox.record(&end.text);
    assert_eq!(end.code, 0);
    assert_eq!(sandbox.names(AGENTS), ["zeta"]);
    sandbox.assert_installed(AGENTS, "zeta", &origin);
    assert!(!sandbox.exists(".claude"));

    let sandbox = Sandbox::new("T-09", &origin);
    let mut terminal = open_menu(&sandbox);
    terminal.choose("Elegir skills");
    terminal.wait_for("¿Qué skills quieres instalar?");
    terminal.toggle("alfa");
    terminal.toggle("media");
    terminal.send(ENTER);
    terminal.wait_for("¿Para qué herramientas?");
    terminal.send(ENTER);
    assert_eq!(terminal.finish().code, 0);
    assert_eq!(sandbox.names(CLAUDE), ["alfa", "media"]);
    assert_eq!(sandbox.names(AGENTS), ["alfa", "media"]);
}

#[test]
fn t10_cancel() {
    for key in [ESC, CTRL_C] {
        for step in ["menú", "skills", "herramientas"] {
            let sandbox = Sandbox::new("T-10", &Origin::sample());
            sandbox.write("archivo.txt", "intacto");
            let before = sandbox.snapshot();
            let mut terminal = open_menu(&sandbox);
            if step != "menú" {
                terminal.choose("Elegir skills");
                terminal.wait_for("¿Qué skills quieres instalar?");
            }
            if step == "herramientas" {
                terminal.toggle("alfa");
                terminal.send(ENTER);
                terminal.wait_for("¿Para qué herramientas?");
            }
            terminal.send(key);
            let end = terminal.finish();
            sandbox.record(&format!("## {key:?} en {step}\n{}", end.text));
            assert_eq!(end.code, 0, "{key:?} en {step}");
            assert!(end.text.contains("No se ha cambiado nada"));
            assert_eq!(sandbox.snapshot(), before);
        }
    }

    for args in [&[][..], &["install", "--all"]] {
        let sandbox = Sandbox::new("T-10", &Origin::sample());
        sandbox.set_gh("exec sleep 30");
        let mut terminal = sandbox.terminal(args);
        if args.is_empty() {
            terminal.wait_for("Enter elegir");
            terminal.choose("Instalar todas");
        }
        terminal.wait_for("Descargando");
        while sandbox.gh_log().is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
        terminal.send(CTRL_C);
        let end = terminal.finish();
        sandbox.record(&format!("## Ctrl+C en la descarga\n{}", end.text));
        assert_eq!(end.code, 0, "{}", end.text);
        assert!(end.text.contains("No se ha cambiado nada"));
        assert!(!end.text.contains("Error"), "{}", end.text);
        assert!(sandbox.snapshot().is_empty());
    }
}

#[test]
fn t11_conflicts() {
    let origin = Origin::sample();
    for from_menu in [true, false] {
        for answer in ["Reemplazar", "Conservar las mías", "esc", "ctrl-c"] {
            let sandbox = Sandbox::new("T-11", &origin);
            assert_eq!(sandbox.run(&["install", "--all"]).code, Some(0));
            sandbox.write(".claude/skills/alfa/SKILL.md", "mi edición");
            sandbox.write(".agents/skills/media/mio.md", "archivo mío");
            fs::remove_dir_all(sandbox.project().join(".claude/skills/zeta")).unwrap();
            let before = sandbox.snapshot();

            let mut terminal = if from_menu {
                let mut terminal = open_menu(&sandbox);
                terminal.choose("Instalar todas");
                terminal.wait_for("¿Para qué herramientas?");
                terminal.send(ENTER);
                terminal
            } else {
                sandbox.terminal(&["install", "--all"])
            };
            let screen = terminal.wait_until("la pregunta completa", |screen| {
                screen.contains("¿Qué hago con ellas?") && screen.contains("Conservar las mías")
            });
            assert!(screen.contains(".claude/skills/alfa"), "{screen}");
            assert!(screen.contains(".agents/skills/media"), "{screen}");
            assert_eq!(sandbox.snapshot(), before, "copió antes de preguntar");
            match answer {
                "esc" => terminal.send(ESC),
                "ctrl-c" => terminal.send(CTRL_C),
                option => terminal.choose(option),
            }
            let end = terminal.finish();
            sandbox.record(&format!("## menú: {from_menu}, {answer}\n{}", end.text));
            assert_eq!(end.code, 0, "{}", end.text);
            assert_eq!(end.text.matches("¿Qué hago con ellas?").count(), 1);

            match answer {
                "Reemplazar" => {
                    assert_eq!(end.text.matches("reemplazada ").count(), 2);
                    for folder in [CLAUDE, AGENTS] {
                        for name in ALL {
                            sandbox.assert_installed(folder, name, &origin);
                        }
                    }
                }
                "Conservar las mías" => {
                    assert_eq!(end.text.matches("omitida ").count(), 2);
                    assert_eq!(end.text.matches("nueva ").count(), 1);
                    sandbox.assert_installed(CLAUDE, "zeta", &origin);
                    let after = sandbox.snapshot();
                    for (path, state) in &before {
                        if path.is_file() {
                            assert_eq!(after.get(path), Some(state), "cambió {path:?}");
                        }
                    }
                }
                _ => assert_eq!(sandbox.snapshot(), before),
            }
            sandbox.assert_no_staging();
        }
    }
}
