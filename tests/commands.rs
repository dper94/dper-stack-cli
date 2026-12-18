mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use support::{AGENTS, CLAUDE, Origin, Sandbox};

const ALL: [&str; 3] = ["alfa", "media", "zeta"];

#[test]
fn t01_list() {
    let sandbox = Sandbox::new("T-01", &Origin::sample());

    let run = sandbox.run(&["list"]);
    assert_eq!(run.code, Some(0));
    assert_eq!(run.stdout, "alfa\nmedia\nzeta\n");
    assert!(
        sandbox
            .gh_log()
            .contains("repos/dper94/dper-stack/tarball/HEAD")
    );

    sandbox.set_origin(&Origin::sample().file("beta/SKILL.md", "# Beta\n"));
    assert_eq!(sandbox.run(&["list"]).stdout, "alfa\nbeta\nmedia\nzeta\n");
}

#[test]
fn t02_install_all() {
    let origin = Origin::sample();
    for in_git_repository in [true, false] {
        let sandbox = Sandbox::new("T-02", &origin);
        let nested = sandbox.project().join("src/nested");
        fs::create_dir_all(&nested).unwrap();
        let root = if in_git_repository {
            fs::create_dir(sandbox.project().join(".git")).unwrap();
            sandbox.project()
        } else {
            nested.clone()
        };

        let mut command = sandbox.command(&["install", "--all"]);
        command.current_dir(&nested);
        let run = sandbox.run_command(command, &["install", "--all"]);

        assert_eq!(run.code, Some(0), "{}", run.all());
        assert!(
            run.stdout
                .contains(&format!("Proyecto: {}\n", root.display()))
        );
        assert_eq!(run.stdout.matches("nueva ").count(), 6);
        let prefix = if in_git_repository { "" } else { "src/nested/" };
        for folder in [CLAUDE, AGENTS] {
            assert!(run.stdout.contains(folder));
            let installed = format!("{prefix}{folder}");
            assert_eq!(sandbox.names(&installed), ALL);
            for name in ALL {
                sandbox.assert_installed(&installed, name, &origin);
            }
            let mode = |file: &str| {
                let path = sandbox.project().join(&installed).join(file);
                fs::metadata(path).unwrap().permissions().mode()
            };
            assert_ne!(mode("media/scripts/run.sh") & 0o100, 0);
            assert_eq!(mode("media/SKILL.md") & 0o111, 0);
            let base = installed.trim_end_matches("/skills");
            assert_eq!(sandbox.names(base), ["skills"], "quedan temporales");
        }
        assert_eq!(sandbox.exists(CLAUDE), in_git_repository);
    }
}

#[test]
fn t03_selection() {
    let origin = Origin::sample();
    // Argumentos, skills esperadas en .claude y skills esperadas en .agents.
    let cases: [(&[&str], &[&str], &[&str]); 5] = [
        (&["zeta"], &["zeta"], &["zeta"]),
        (&["zeta", "alfa"], &["alfa", "zeta"], &["alfa", "zeta"]),
        (&["alfa", "--tools", "opencode"], &[], &["alfa"]),
        (&["alfa", "--tools", "claude"], &["alfa"], &[]),
        (
            &["--all", "--tools=codex,antigravity,opencode"],
            &[],
            &["alfa", "media", "zeta"],
        ),
    ];
    for (args, claude, agents) in cases {
        let sandbox = Sandbox::new("T-03", &origin);
        let args = [&["install"], args].concat();
        let run = sandbox.run(&args);
        assert_eq!(run.code, Some(0), "{}", run.all());
        for (folder, expected) in [(CLAUDE, claude), (AGENTS, agents)] {
            assert_eq!(sandbox.names(folder), expected, "{args:?} en {folder}");
            for name in expected {
                sandbox.assert_installed(folder, name, &origin);
            }
        }
        assert_eq!(sandbox.exists(".claude"), !claude.is_empty());
        assert_eq!(sandbox.exists(".agents"), !agents.is_empty());
        assert_eq!(
            run.stdout.matches("nueva ").count(),
            claude.len() + agents.len()
        );
    }
}

#[test]
fn t06_reinstall() {
    let origin = Origin::sample();
    let sandbox = Sandbox::new("T-06", &origin);
    assert_eq!(sandbox.run(&["install", "--all"]).code, Some(0));

    sandbox.write(".claude/skills/alfa/SKILL.md", "mi edición");
    sandbox.write(".claude/skills/alfa/extra/sobra.md", "sobra");
    fs::remove_file(sandbox.project().join(".agents/skills/media/SKILL.md")).unwrap();
    sandbox.write(".claude/skills/propia/SKILL.md", "ajena al origen");
    let before = sandbox.snapshot();

    let refused = sandbox.run(&["install", "--all"]);
    assert_eq!(refused.code, Some(1));
    assert!(refused.stderr.contains(".claude/skills/alfa\n"));
    assert!(refused.stderr.contains(".agents/skills/media\n"));
    assert!(!refused.stderr.contains("zeta"));
    assert!(refused.stderr.contains("--yes"));
    assert_eq!(sandbox.snapshot(), before);

    let replaced = sandbox.run(&["install", "--all", "--yes"]);
    assert_eq!(replaced.code, Some(0), "{}", replaced.all());
    assert_eq!(replaced.stdout.matches("reemplazada ").count(), 2);
    assert_eq!(replaced.stdout.matches("sin cambios ").count(), 4);
    for folder in [CLAUDE, AGENTS] {
        for name in ALL {
            sandbox.assert_installed(folder, name, &origin);
        }
    }
    sandbox.assert_no_staging();

    // Las idénticas y las ajenas conservan contenido, identidad y fecha.
    let after = sandbox.snapshot();
    let untouched = |skill: &str| {
        let folder = sandbox.project().join(skill);
        let pick = |state: &std::collections::BTreeMap<std::path::PathBuf, String>| {
            state
                .iter()
                .filter(|(path, _)| path.starts_with(&folder))
                .map(|(path, value)| (path.clone(), value.clone()))
                .collect::<Vec<_>>()
        };
        assert!(!pick(&before).is_empty());
        assert_eq!(pick(&before), pick(&after), "{skill} cambió");
    };
    untouched(".claude/skills/propia");
    untouched(".claude/skills/zeta");
    untouched(".claude/skills/media");
    untouched(".agents/skills/alfa");

    let again = sandbox.run(&["install", "--all"]);
    assert_eq!(again.code, Some(0));
    assert_eq!(again.stdout.matches("sin cambios ").count(), 6);
    assert_eq!(sandbox.snapshot(), after);
}
