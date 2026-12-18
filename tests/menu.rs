mod support;

use std::fs;
use std::time::Duration;

use support::{AGENTS, CLAUDE, CTRL_C, DOWN, ENTER, ESC, Origin, Release, Sandbox, Terminal, UP};

const BRAIN: &str = include_str!("../assets/brain.txt");
const SMALL_BRAIN: &str = include_str!("../assets/brain-small.txt");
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
    assert!(
        !sandbox.gh_log().contains("tarball"),
        "descargó las skills antes de elegir"
    );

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
        while !sandbox.gh_log().contains("tarball") {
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

fn brain_rows(screen: &str) -> Vec<String> {
    let rows = BRAIN.lines().count();
    screen.lines().take(rows).map(str::to_owned).collect()
}

#[test]
fn t14_animated_brain() {
    let rows = BRAIN.lines().count() as u16;
    let origin = Origin::sample();

    // Con color real, el degradado recorre magenta, violeta y pink, y cambia con el tiempo.
    let sandbox = Sandbox::new("T-14", &origin);
    let mut terminal = sandbox.terminal_with(&[], &[("COLORTERM", "truecolor")], (24, 80));
    let first_screen = terminal.wait_for("Enter elegir");
    let mut frames = vec![terminal.colors(0..rows)];
    for _ in 0..3 {
        std::thread::sleep(Duration::from_millis(300));
        let frame = terminal.colors(0..rows);
        assert_ne!(Some(&frame), frames.last(), "los colores no se mueven");
        frames.push(frame);
    }
    for frame in &frames {
        let near = |(r, g, b): (i32, i32, i32)| {
            frame.values().any(|color| match color {
                vt100::Color::Rgb(x, y, z) => {
                    let distance = |a: i32, b: &u8| (a - i32::from(*b)).abs();
                    distance(r, x) + distance(g, y) + distance(b, z) < 40
                }
                _ => panic!("letra sin color: {color:?}"),
            })
        };
        assert!(near((255, 0, 255)), "falta el magenta");
        assert!(near((138, 60, 255)), "falta el violeta");
        assert!(near((255, 105, 180)), "falta el pink");
    }
    let drawing = brain_rows(&first_screen);
    assert_eq!(
        brain_rows(&terminal.screen()),
        drawing,
        "el dibujo no debe moverse"
    );
    sandbox.record(&first_screen);

    // Al cambiar el tamaño de la ventana, el cerebro se oculta si no cabe y vuelve si cabe.
    terminal.resize(12, 80);
    terminal.wait_until("el menú sin cerebro", |screen| {
        screen.contains("Enter elegir") && !screen.contains("~~~~")
    });
    terminal.resize(24, 80);
    terminal.wait_until("el cerebro de nuevo", |screen| {
        brain_rows(screen) == drawing
    });

    // La animación no impide usar el menú.
    terminal.choose("Salir");
    assert_eq!(terminal.finish().code, 0);

    // Sin color real se anima con la paleta de 256 colores.
    let mut terminal = open_menu(&sandbox);
    let before = terminal.colors(0..rows);
    let is_indexed = |color: &vt100::Color| matches!(color, vt100::Color::Idx(_));
    assert!(before.values().all(is_indexed));
    std::thread::sleep(Duration::from_millis(500));
    assert_ne!(terminal.colors(0..rows), before);
    terminal.send(ESC);
    assert_eq!(terminal.finish().code, 0);

    // NO_COLOR muestra el mismo dibujo, quieto y sin color.
    let mut terminal = sandbox.terminal_with(&[], &[("NO_COLOR", "1")], (24, 80));
    let still = terminal.wait_for("Enter elegir");
    assert_eq!(brain_rows(&still), drawing);
    let colors = terminal.colors(0..24);
    assert!(colors.values().all(|c| *c == vt100::Color::Default));
    terminal.choose("Salir");
    assert_eq!(terminal.finish().code, 0);

    // Si el cerebro no cabe, el menú sigue siendo utilizable.
    for size in [(12, 80), (24, 50)] {
        let mut terminal = sandbox.terminal_with(&[], &[], size);
        let screen = terminal.wait_for("Enter elegir");
        sandbox.record(&format!("## {size:?}\n{screen}"));
        assert!(!screen.contains("~~~~"), "{screen}");
        for text in ["Instalar todas", "Elegir skills", "Salir"] {
            assert!(screen.contains(text), "{screen}");
        }
        terminal.choose("Salir");
        assert_eq!(terminal.finish().code, 0);
    }
}

#[test]
fn t15_typed_title() {
    const TITLE: &str = "DPER STACK";
    let title_row = BRAIN.lines().count() as u16 + 1;
    let sandbox = Sandbox::new("T-15", &Origin::sample());

    let mut terminal = sandbox.terminal_with(&[], &[("COLORTERM", "truecolor")], (24, 80));
    terminal.wait_for("Enter elegir");
    let title = |terminal: &Terminal| {
        let screen = terminal.screen();
        let line = screen.lines().nth(title_row.into()).unwrap_or_default();
        line.trim().to_owned()
    };
    // Crece letra a letra, siempre con el cursor detrás, hasta completarse.
    let mut steps = vec![title(&terminal)];
    while !title(&terminal).starts_with(TITLE) {
        assert!(terminal.started.elapsed() < Duration::from_secs(2));
        let step = title(&terminal);
        if steps.last() != Some(&step) {
            steps.push(step);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    sandbox.record(&steps.join("\n"));
    assert!(steps.len() >= 5, "no se escribió poco a poco: {steps:?}");
    for pair in steps.windows(2) {
        let written = |step: &str| step.strip_suffix('_').map(str::to_owned);
        let (before, after) = (written(&pair[0]), written(&pair[1]));
        let (Some(before), Some(after)) = (before, after) else {
            continue;
        };
        assert!(TITLE.starts_with(after.as_str()), "{steps:?}");
        assert!(after.starts_with(before.trim_end()), "{steps:?}");
    }

    // Comparte el degradado del cerebro, se mueve, y el cursor parpadea.
    let colors = terminal.colors(title_row..title_row + 1);
    assert!(colors.len() >= 9);
    for color in colors.values() {
        let vt100::Color::Rgb(red, green, blue) = color else {
            panic!("letra sin color: {color:?}");
        };
        assert!(*red >= 138 && *green <= 105 && *blue >= 180, "{color:?}");
    }
    terminal.wait_until("el cursor se apaga", |screen| !screen.contains("STACK_"));
    terminal.wait_until("el cursor se enciende", |screen| screen.contains("STACK_"));
    assert_ne!(terminal.colors(title_row..title_row + 1), colors);
    terminal.choose("Salir");
    assert_eq!(terminal.finish().code, 0);

    // El menú responde aunque el título no haya terminado.
    let mut terminal = open_menu(&sandbox);
    terminal.send(ESC);
    assert_eq!(terminal.finish().code, 0);

    // Con NO_COLOR aparece completo y sin cursor desde el principio.
    let mut terminal = sandbox.terminal_with(&[], &[("NO_COLOR", "1")], (24, 80));
    terminal.wait_for("Enter elegir");
    assert_eq!(title(&terminal), TITLE);
    terminal.send(ESC);
    assert_eq!(terminal.finish().code, 0);
}

#[test]
fn t16_small_terminal() {
    let names: Vec<String> = (0..20).map(|n| format!("skill-{n:02}")).collect();
    let origin = names.iter().fold(Origin::default(), |origin, name| {
        origin.file(&format!("{name}/SKILL.md"), "# Skill\n")
    });
    // Panel bajo, como el de un editor, y también estrecho: la ayuda ocupa dos líneas.
    for (rows, cols) in [(12, 80), (8, 80), (6, 80), (12, 45), (8, 45)] {
        let sandbox = Sandbox::new("T-16", &origin);
        sandbox.write(".claude/skills/ajena/SKILL.md", "ajena");
        sandbox.set_release(&Release::runnable("99.0.0"));
        let mut terminal = sandbox.terminal_with(&[], &[("NO_COLOR", "1")], (rows, cols));
        terminal.wait_for("Actualizar a");

        // Todas las opciones se alcanzan en ambos sentidos, con la seleccionada a la vista.
        let main = [
            "Instalar todas",
            "Elegir skills",
            "Eliminar skills",
            "Salir",
            "Actualizar a",
        ];
        for option in main.iter().chain(&main[..2]) {
            let screen = terminal.wait_for(&format!("> {option}"));
            let cursors = main.iter().filter(|o| screen.contains(&format!("> {o}")));
            assert_eq!(cursors.count(), 1, "{screen}");
            assert!(screen.contains("¿Qué quieres hacer?"), "{screen}");
            assert!(screen.contains("mover · Enter"), "{screen}");
            terminal.send(DOWN);
        }
        terminal.wait_for("> Eliminar skills");
        terminal.send(UP);
        terminal.wait_for("> Elegir skills");
        terminal.send(ENTER);

        // La lista se desplaza hasta el final y vuelve, sin filas repetidas.
        terminal.wait_for("> [ ] skill-00");
        terminal.send(ENTER);
        terminal.wait_for("Marca al menos una skill");
        let last = names.len() - 1;
        for position in (1..=last).chain((0..last).rev()) {
            let previous = cursor_position(&terminal.screen());
            terminal.send(if position > previous { DOWN } else { UP });
            let screen = terminal.wait_for(&format!("> [ ] skill-{position:02}"));
            assert_one_cursor(&screen);
            assert!(screen.contains("¿Qué skills quieres instalar?"), "{screen}");
            for name in &names {
                assert!(
                    screen.matches(name.as_str()).count() <= 1,
                    "{name}:\n{screen}"
                );
            }
        }
        sandbox.record(&format!("## {rows} × {cols}\n{}", terminal.screen()));

        terminal.toggle("skill-17");
        terminal.send(ENTER);
        terminal.wait_for("¿Para qué herramientas?");
        terminal.send(ENTER);
        assert_eq!(terminal.finish().code, 0);
        assert_eq!(sandbox.names(AGENTS), ["skill-17"]);
    }
}

fn assert_one_cursor(screen: &str) {
    let options = screen.lines().skip_while(|line| !line.starts_with("? "));
    let cursors = options.filter(|line| line.starts_with("> ")).count();
    assert_eq!(cursors, 1, "{screen}");
}

fn cursor_position(screen: &str) -> usize {
    let line = screen.lines().find(|line| line.starts_with("> [")).unwrap();
    line.rsplit('-').next().unwrap().trim().parse().unwrap()
}

#[test]
fn t17_small_brain() {
    let start = |variables: &[(&str, &str)], size| {
        let sandbox = Sandbox::new("T-17", &Origin::sample());
        assert_eq!(sandbox.run(&["install", "--all"]).code, Some(0));
        sandbox.write(".claude/skills/alfa/SKILL.md", "mi edición");
        sandbox.set_release(&Release::runnable("99.0.0"));
        let terminal = sandbox.terminal_with(&[], variables, size);
        terminal.wait_for("Actualizar a 99.0.0");
        terminal.wait_for("Actualizar skills (1)");
        (sandbox, terminal)
    };
    let has = |screen: &str, brain: &str| brain.lines().all(|line| screen.contains(line));

    // Todo el menú al lado del cerebro, también con la altura justa.
    for rows in [10, 15, 23] {
        let (sandbox, mut terminal) = start(&[], (rows, 80));
        let screen = terminal.wait_for("DPER STACK");
        sandbox.record(&format!("## {rows} × 80\n{screen}"));
        assert!(has(&screen, SMALL_BRAIN), "{screen}");
        for text in [
            "Hay una versión nueva: 99.0.0 (tienes la",
            "¿Qué quieres hacer?",
            "> Instalar todas",
            "Elegir skills",
            "Eliminar skills",
            "Salir",
            "Esc cancelar]",
        ] {
            assert!(screen.contains(text), "falta {text}:\n{screen}");
        }
        // Colores animados.
        let colors = terminal.colors(0..9);
        let distinct: std::collections::BTreeSet<String> =
            colors.values().map(|color| format!("{color:?}")).collect();
        assert!(distinct.len() > 5, "{distinct:?}");
        terminal.wait_until("cambian los colores", |_| terminal.colors(0..9) != colors);
        terminal.send(ESC);
        assert_eq!(terminal.finish().code, 0);
    }

    // Con 9 filas se desplazan las opciones y el cerebro sigue entero.
    let (_, mut terminal) = start(&[("NO_COLOR", "1")], (9, 80));
    for option in ["Elegir skills", "Eliminar skills", "Salir", "Actualizar a"] {
        terminal.send(DOWN);
        let screen = terminal.wait_for(&format!("> {option}"));
        assert!(has(&screen, SMALL_BRAIN), "{screen}");
        assert!(screen.contains("DPER STACK"), "{screen}");
    }

    // Al cambiar el tamaño pasa de una disposición a otra sin dejar restos.
    for ((rows, columns), large, small) in [
        ((24, 80), true, false),
        ((12, 80), false, true),
        ((8, 80), false, false),
        ((12, 60), false, false),
        ((12, 80), false, true),
        ((24, 80), true, false),
    ] {
        terminal.resize(rows, columns);
        let screen = terminal.wait_until("la nueva disposición", |screen| {
            has(screen, BRAIN) == large
                && has(screen, SMALL_BRAIN) == small
                && (large || small || !screen.contains("||"))
                && screen.contains("> Actualizar a")
        });
        assert_eq!(screen.matches("¿Qué quieres hacer?").count(), 1);
        assert_eq!(screen.matches("> Actualizar a").count(), 1);
    }
    terminal.send(ESC);
    assert_eq!(terminal.finish().code, 0);
}

#[test]
fn t18_stable_letters() {
    // Las fuentes con ligaduras unen letras vecinas del mismo color. Si esos grupos cambiaran con
    // la animación, las letras parecerían moverse.
    let sandbox = Sandbox::new("T-18", &Origin::sample());
    for (rows, drawing) in [(24, BRAIN), (12, SMALL_BRAIN)] {
        let variables = [("COLORTERM", "truecolor")];
        let mut terminal = sandbox.terminal_with(&[], &variables, (rows, 80));
        terminal.wait_for("DPER STACK");
        let height = drawing.lines().count() as u16;
        let width = drawing.lines().map(str::len).max().unwrap();
        for _ in 0..40 {
            let colors = terminal.colors(0..height);
            let is_brain = |column: &u16| rows == 24 || usize::from(*column) < width;
            for ((row, column), color) in colors.iter().filter(|((_, c), _)| is_brain(c)) {
                let next = colors.get(&(*row, column + 1));
                assert!(
                    next != Some(color),
                    "fila {row}, columna {column}: {color:?}"
                );
            }
            let screen = terminal.screen();
            assert!(drawing.lines().all(|line| screen.contains(line)));
            std::thread::sleep(Duration::from_millis(50));
        }
        terminal.send(ESC);
        assert_eq!(terminal.finish().code, 0);
    }
}
