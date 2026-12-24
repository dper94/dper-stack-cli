mod support;

use std::fs;
use std::path::Path;

use support::{
    AGENTS, BINARY_NAME, CHECKSUM_NAME, CLAUDE, OFFLINE, Origin, Release, Run, SLOW, Sandbox,
    read_files,
};

const INSTALLED: &str = env!("CARGO_PKG_VERSION");
const TOKEN: &str = "ghp_tokenficticio1234567890";

fn sandbox(task: &str) -> Sandbox {
    Sandbox::for_spec("004", task, &Origin::sample())
}

fn succeed_with_token(sandbox: &Sandbox, args: &[&str]) -> Run {
    let mut command = sandbox.command(args);
    command.env("GH_TOKEN", TOKEN).env("GITHUB_TOKEN", TOKEN);
    let run = sandbox.run_command(command, args);
    assert_eq!(run.code, Some(0), "{args:?}: {}", run.all());
    assert!(!run.all().contains(TOKEN));
    for contents in read_files(sandbox.root()).into_values() {
        assert!(!String::from_utf8_lossy(&contents).contains(TOKEN));
    }
    run
}

#[test]
fn t01_skills_without_gh() {
    let sandbox = sandbox("T-01");
    let origin = Origin::sample();

    let run = succeed_with_token(&sandbox, &["list"]);
    assert_eq!(run.stdout, "alfa\nmedia\nzeta\n");
    succeed_with_token(&sandbox, &["install", "--all"]);
    for folder in [CLAUDE, AGENTS] {
        for name in ["alfa", "media", "zeta"] {
            sandbox.assert_installed(folder, name, &origin);
        }
    }

    let newer = origin.file("alfa/SKILL.md", "# Alfa 2\n");
    sandbox.set_origin(&newer);
    succeed_with_token(&sandbox, &["update", "--skills", "--yes"]);
    sandbox.assert_installed(CLAUDE, "alfa", &newer);
    succeed_with_token(&sandbox, &["remove", "--all", "--yes"]);
    assert!(sandbox.names(CLAUDE).is_empty() && sandbox.names(AGENTS).is_empty());

    let log = sandbox.curl_log();
    let url = "https://github.com/dper94/dper-stack/archive/HEAD.tar.gz";
    assert_eq!(log.lines().count(), 4, "{log}");
    assert!(log.lines().all(|call| call.ends_with(url)), "{log}");
    sandbox.assert_public_downloads();
    sandbox.record(&log);
}

#[test]
fn t02_update_without_gh() {
    let release = Release::runnable("99.0.0");
    let mut sandbox = sandbox("T-02");
    let program = sandbox.install_copy();
    sandbox.set_release(&release);

    let notice = "Hay una versión nueva: 99.0.0";
    for args in [&["list"][..], &["install", "--all"]] {
        let end = sandbox.terminal(args).finish();
        sandbox.record(&end.text);
        assert_eq!(end.code, 0, "{}", end.text);
        assert!(end.text.contains(notice), "{}", end.text);
    }
    let mut menu = sandbox.terminal(&[]);
    menu.wait_for("Actualizar a 99.0.0");
    menu.choose("Salir");
    assert_eq!(menu.finish().code, 0);

    let old = fs::read(&program).unwrap();
    for (case, missing, tag, expected) in [
        (
            "sin binario",
            Some(BINARY_NAME),
            "v99.0.0",
            "está incompleta",
        ),
        (
            "sin suma",
            Some(CHECKSUM_NAME),
            "v99.0.0",
            "está incompleta",
        ),
        ("etiqueta rara", None, "nightly", "no se reconoce"),
    ] {
        let mut wrong = release.clone();
        wrong.missing = missing;
        wrong.tag = tag.to_owned();
        sandbox.set_release(&wrong);
        let run = sandbox.run(&["update"]);
        assert_eq!(run.code, Some(1), "{case}: {}", run.all());
        assert!(run.stderr.contains(expected), "{case}: {}", run.stderr);
        assert!(fs::read(&program).unwrap() == old, "{case}");
    }
    sandbox.set_release_response("respond 302 /dev/null \"${url%/latest}\"");
    let run = sandbox.run(&["update"]);
    assert_eq!(run.code, Some(1));
    assert!(run.stderr.contains("todavía no hay ninguna versión"));

    sandbox.set_release(&release);
    sandbox.clear_curl_log();
    let run = succeed_with_token(&sandbox, &["update"]);
    assert!(
        run.stdout
            .contains(&format!("de la {INSTALLED} a la 99.0.0"))
    );
    assert!(fs::read(&program).unwrap() == release.binary);
    let log = sandbox.curl_log();
    let releases = "https://github.com/dper94/dper-stack-cli/releases";
    let urls: Vec<&str> = log
        .lines()
        .filter_map(|call| call.split_whitespace().last())
        .collect();
    let expected = [
        format!("{releases}/latest"),
        format!("{releases}/download/v99.0.0/{CHECKSUM_NAME}"),
        format!("{releases}/download/v99.0.0/{BINARY_NAME}"),
    ];
    assert_eq!(urls, expected);
    sandbox.assert_public_downloads();
    sandbox.record(&log);
}

#[test]
fn t03_github_failures() {
    let mut sandbox = sandbox("T-03");
    let program = sandbox.install_copy();
    let installed = sandbox.run(&["install", "--all"]);
    assert_eq!(installed.code, Some(0), "{}", installed.all());
    let before = sandbox.snapshot();
    let old = fs::read(&program).unwrap();
    let orders: [(&[&str], &str); 5] = [
        (&["list"], "dper94/dper-stack:"),
        (&["install", "--all"], "dper94/dper-stack:"),
        (&["update", "--skills", "--yes"], "dper94/dper-stack:"),
        (&["remove", "--all", "--yes"], "dper94/dper-stack:"),
        (&["update"], "dper94/dper-stack-cli:"),
    ];
    let check = |args: &[&str], path: Option<&Path>, expected: &[&str]| {
        let mut command = sandbox.command(args);
        if let Some(path) = path {
            command.env("PATH", path);
        }
        let run = sandbox.run_command(command, args);
        assert_eq!(run.code, Some(1), "{args:?}: {}", run.all());
        for text in expected {
            assert!(run.stderr.contains(text), "{args:?}: {}", run.stderr);
        }
        let words = run.stderr.replace("github", "");
        assert!(!words.contains("gh "), "menciona gh: {}", run.stderr);
        assert!(sandbox.snapshot() == before, "{args:?} cambió el proyecto");
        assert!(fs::read(&program).unwrap() == old, "{args:?}");
    };

    let connection = ["no se pudo conectar con GitHub", "Revisa tu conexión"];
    for (behavior, expected) in [
        (OFFLINE, &connection[..]),
        (SLOW, &connection),
        ("respond 404 /dev/null", &["código 404"]),
        ("respond 500 /dev/null", &["código 500"]),
    ] {
        sandbox.record(&format!("## {behavior}"));
        sandbox.set_skills_response(behavior);
        sandbox.set_release_response(behavior);
        for (args, repository) in orders {
            check(args, None, &[expected, &[repository]].concat());
        }
    }
    let empty = sandbox.root().join("home");
    for (args, _) in orders {
        check(args, Some(&empty), &["hace falta curl"]);
    }

    sandbox.set_origin(&Origin::sample());
    for behavior in [OFFLINE, SLOW, "respond 500 /dev/null"] {
        sandbox.set_release_response(behavior);
        let end = sandbox.terminal(&["list"]).finish();
        assert_eq!(end.code, 0, "{}", end.text);
        assert!(!end.text.contains("Error"), "{}", end.text);
        assert!(!end.text.contains("versión nueva"), "{}", end.text);
    }
}
