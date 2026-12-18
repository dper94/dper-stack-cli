mod support;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use support::{AGENTS, CLAUDE, Origin, Sandbox, read_files, snapshot};

#[test]
fn t04_usage_errors() {
    let sandbox = Sandbox::new("T-04", &Origin::sample());
    sandbox.write("archivo.txt", "intacto");
    let before = sandbox.snapshot();
    let tools = "claude, codex, antigravity, opencode";
    let cases: [(&[&str], &[&str]); 10] = [
        (&["install"], &["--all", "Uso:"]),
        (&["install", "--all", "alfa"], &["no ambos", "Uso:"]),
        (
            &["install", "nada", "alfa", "otra"],
            &["nada, otra", "alfa, media, zeta"],
        ),
        (&["install", "--all", "--tools", ""], &[tools]),
        (&["install", "--all", "--tools"], &[tools]),
        (
            &["install", "--all", "--tools", "claude,vim"],
            &["vim", tools],
        ),
        (&["install", "--all=si"], &["--all", "Uso:"]),
        (&["install", "--fuerza"], &["--fuerza", "Uso:"]),
        (&["borrar"], &["borrar", "Uso:"]),
        (&["list", "alfa"], &["alfa", "Uso:"]),
    ];
    for (args, expected) in cases {
        let run = sandbox.run(args);
        assert_eq!(run.code, Some(1), "{args:?}");
        assert_eq!(run.stdout, "", "{args:?}");
        for text in expected {
            assert!(run.stderr.contains(text), "{args:?}: {}", run.stderr);
        }
        assert_eq!(sandbox.snapshot(), before, "{args:?}");
    }

    let help = sandbox.run(&["--help"]);
    assert_eq!(help.code, Some(0));
    assert!(help.stdout.starts_with("Uso:"));
}

#[test]
fn t05_origin_errors() {
    const TOKEN: &str = "ghp_tokenficticio1234567890";
    let sandbox = Sandbox::new("T-05", &Origin::sample());
    sandbox.write("archivo.txt", "intacto");
    let before = sandbox.snapshot();
    let check = |case: &str, without_gh: bool, expected: &[&str]| {
        sandbox.record(&format!("## {case}"));
        let mut command = sandbox.command(&["install", "--all"]);
        command.env("GH_TOKEN", TOKEN).env("GH_DEBUG", "api");
        if without_gh {
            command.env("PATH", sandbox.root().join("home"));
        }
        let run = sandbox.run_command(command, &["install", "--all"]);
        assert_eq!(run.code, Some(1), "{case}: {}", run.all());
        for text in expected {
            assert!(run.stderr.contains(text), "{case}: {}", run.stderr);
        }
        assert!(!run.all().contains(TOKEN), "{case} muestra el token");
        assert_eq!(sandbox.snapshot(), before, "{case}");
    };

    check("sin gh", true, &["hace falta GitHub CLI", "cli.github.com"]);

    sandbox.set_gh("echo 'To get started with GitHub CLI, please run:  gh auth login' >&2; exit 4");
    check("sin sesión", false, &["gh auth login"]);

    sandbox.set_gh("echo 'gh: Bad credentials (HTTP 401)' >&2; exit 1");
    check("token inválido", false, &["gh auth login"]);

    sandbox.set_gh("echo 'gh: Not Found (HTTP 404)' >&2; exit 1");
    check(
        "sin acceso",
        false,
        &["no puede acceder a dper94/dper-stack"],
    );

    sandbox.set_gh("echo 'dial tcp: connection refused' >&2; exit 1");
    check(
        "sin red",
        false,
        &["no se pudieron descargar", "connection refused"],
    );

    // Como gh con GH_DEBUG: filtraría el token si el CLI le pasara esa variable.
    sandbox.set_gh("[ -n \"$GH_DEBUG\" ] && echo \"Authorization: $GH_TOKEN\" >&2; exit 1");
    check("depuración de gh", false, &["no se pudieron descargar"]);

    let tarball = Origin::sample().tarball();
    sandbox.set_tarball(&tarball[..tarball.len() / 2]);
    check("descarga cortada", false, &["no se pudieron descargar"]);

    sandbox.set_origin(&Origin::default().file("README.md", "vacío"));
    check("origen sin skills", false, &["no hay ninguna skill"]);

    sandbox.set_origin(&Origin::sample().link("alfa/enlace"));
    check("enlace en una skill", false, &["alfa/enlace"]);

    // Ninguna instalación correcta debe guardar el token.
    sandbox.set_origin(&Origin::sample());
    let mut command = sandbox.command(&["install", "--all"]);
    command.env("GH_TOKEN", TOKEN);
    let run = sandbox.run_command(command, &["install", "--all"]);
    assert_eq!(run.code, Some(0));
    assert!(!run.all().contains(TOKEN));
    for contents in read_files(sandbox.root()).into_values() {
        assert!(!String::from_utf8_lossy(&contents).contains(TOKEN));
    }
}

#[test]
fn t07_unsafe_paths() {
    let origin = Origin::sample();
    for base in [".claude", ".agents"] {
        for level in ["", "/skills", "/skills/alfa"] {
            for is_link in [true, false] {
                let sandbox = Sandbox::new("T-07", &origin);
                let outside = sandbox.root().join("fuera");
                fs::create_dir(&outside).unwrap();
                fs::write(outside.join("importante.txt"), "no tocar").unwrap();
                let path = sandbox.project().join(format!("{base}{level}"));
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                if is_link {
                    symlink(&outside, &path).unwrap();
                } else {
                    fs::write(&path, "soy un archivo").unwrap();
                }
                let before = (sandbox.snapshot(), snapshot(&outside));

                let run = sandbox.run(&["install", "--all", "--yes"]);
                assert_eq!(run.code, Some(1), "{}", run.all());
                assert!(run.stderr.contains(&path.display().to_string()));
                assert_eq!((sandbox.snapshot(), snapshot(&outside)), before);
            }
        }
    }
}

#[test]
fn t12_copy_errors() {
    let old = Origin::sample();
    let new = old
        .clone()
        .file("alfa/SKILL.md", "# Alfa 2\n")
        .file("nueva/SKILL.md", "# Nueva\n");

    // Se puede preparar la copia, pero no colocarla en .claude/skills.
    let sandbox = Sandbox::new("T-12", &old);
    assert_eq!(sandbox.run(&["install", "--all"]).code, Some(0));
    sandbox.set_origin(&new);
    let locked = Locked::new(&sandbox.project().join(CLAUDE));
    let run = sandbox.run(&["install", "--all", "--yes"]);
    drop(locked);
    assert_eq!(run.code, Some(1), "{}", run.all());
    assert_eq!(run.stdout.matches("permiso denegado").count(), 2);
    assert!(run.stdout.contains("reemplazada   alfa"));
    assert!(run.stdout.contains("nueva         nueva"));
    assert!(run.stdout.contains("fallida       alfa: permiso denegado"));
    assert!(run.stderr.contains("no se completó"));
    sandbox.assert_installed(AGENTS, "alfa", &new);
    sandbox.assert_installed(AGENTS, "nueva", &new);
    sandbox.assert_installed(CLAUDE, "alfa", &old);
    assert!(!sandbox.exists(".claude/skills/nueva"));
    sandbox.assert_no_staging();

    // Ni siquiera se puede preparar: no cambia ninguna carpeta.
    let sandbox = Sandbox::new("T-12", &old);
    assert_eq!(sandbox.run(&["install", "--all"]).code, Some(0));
    sandbox.set_origin(&new);
    for base in [".claude", ".agents"] {
        let locked = Locked::new(&sandbox.project().join(base));
        let run = sandbox.run(&["install", "--all", "--yes"]);
        drop(locked);
        assert_eq!(run.code, Some(1), "{}", run.all());
        assert!(run.stdout.contains("permiso denegado"));
        assert!(run.stdout.contains("no instalada"));
        for folder in [CLAUDE, AGENTS] {
            sandbox.assert_installed(folder, "alfa", &old);
            assert!(!sandbox.exists(&format!("{folder}/nueva")));
        }
        sandbox.assert_no_staging();
    }
}

#[test]
fn t13_interruption() {
    // Pocas skills grandes: la señal llega mientras se preparan las copias.
    let preparing = Interruption {
        skills: 12,
        files: 60,
        delays_ms: &[0, 1, 2, 3, 5],
        ready: |sandbox| {
            let names = sandbox.names(".claude");
            names.iter().any(|name| name.starts_with(".dper-stack-"))
        },
    };
    // Muchas skills pequeñas: la señal llega mientras se colocan en su sitio.
    let placing = Interruption {
        skills: 1500,
        files: 0,
        delays_ms: &[0, 0, 0, 1, 1, 2, 2, 3],
        ready: |sandbox| {
            let first = sandbox.project().join(".claude/skills/skill-0000/SKILL.md");
            fs::read_to_string(first).is_ok_and(|text| text == NEW)
        },
    };
    for signal in ["INT", "KILL"] {
        let updated = preparing.run(signal);
        assert!(updated.contains(&0), "SIG{signal} no llegó al preparar");
        let total = placing.skills * 2;
        let updated = placing.run(signal);
        assert!(
            updated.iter().any(|&count| 0 < count && count < total),
            "SIG{signal} no llegó al colocar: {updated:?}"
        );
    }
}

const OLD: &str = "versión anterior\n";
const NEW: &str = "versión nueva\n";

struct Interruption {
    skills: usize,
    files: usize,
    delays_ms: &'static [u64],
    /// Momento a partir del cual se envía la señal.
    ready: fn(&Sandbox) -> bool,
}

impl Interruption {
    fn origin(&self, text: &str) -> Origin {
        let mut origin = Origin::default();
        for skill in 0..self.skills {
            origin = origin.file(&format!("skill-{skill:04}/SKILL.md"), text);
            for file in 0..self.files {
                let path = format!("skill-{skill:04}/docs/{file}.md");
                origin = origin.file(&path, &text.repeat(50));
            }
        }
        origin
    }

    /// Reinstala una vez por retraso y devuelve cuántas skills se actualizaron en cada una.
    fn run(&self, signal: &str) -> Vec<usize> {
        let total = self.skills * 2;
        let (old, new) = (self.origin(OLD), self.origin(NEW));
        let mut history = Vec::new();
        for delay in self.delays_ms {
            let sandbox = Sandbox::new("T-13", &old);
            let mut setup = sandbox.command(&["install", "--all"]);
            assert!(setup.output().unwrap().status.success());
            sandbox.set_origin(&new);

            // La salida va a un archivo: con una tubería llena, el programa se bloquearía.
            let output = sandbox.root().join("salida.txt");
            let mut child = sandbox
                .command(&["install", "--all", "--yes"])
                .stdout(fs::File::create(&output).unwrap())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(20);
            while !(self.ready)(&sandbox) && child.try_wait().unwrap().is_none() {
                assert!(Instant::now() < deadline, "no empezó a copiar");
            }
            std::thread::sleep(Duration::from_millis(*delay));
            Command::new("kill")
                .args([&format!("-{signal}"), &child.id().to_string()])
                .status()
                .unwrap();
            let status = child.wait().unwrap();
            let output = fs::read_to_string(output).unwrap();

            let mut updated = 0;
            for folder in [CLAUDE, AGENTS] {
                let names = sandbox.names(folder);
                assert_eq!(names.len(), self.skills, "faltan skills con SIG{signal}");
                for name in names {
                    let files = read_files(&sandbox.project().join(folder).join(&name));
                    let text = String::from_utf8_lossy(&files[Path::new("SKILL.md")]);
                    let line = if text == NEW { NEW } else { OLD };
                    updated += usize::from(line == NEW);
                    assert_eq!(files.len(), self.files + 1, "{folder}/{name} a medias");
                    for (path, contents) in &files {
                        let expected = match path.to_str() {
                            Some("SKILL.md") => line.to_owned(),
                            _ => line.repeat(50),
                        };
                        assert!(
                            contents == expected.as_bytes(),
                            "{folder}/{name} quedó a medias con SIG{signal}"
                        );
                    }
                }
            }
            sandbox.record(&format!(
                "SIG{signal} a los {delay} ms: {status}, {updated} de {total} actualizadas"
            ));
            history.push(updated);

            if status.code().is_some() {
                assert_eq!(status.code(), Some(if updated == total { 0 } else { 1 }));
                sandbox.assert_no_staging();
                assert_eq!(output.matches("reemplazada ").count(), updated);
                assert_eq!(output.matches("no instalada ").count(), total - updated);
            }
        }
        history
    }
}

/// Carpeta sin permiso de escritura hasta que se suelta.
struct Locked(std::path::PathBuf);

impl Locked {
    fn new(path: &Path) -> Self {
        fs::set_permissions(path, fs::Permissions::from_mode(0o555)).unwrap();
        Self(path.to_owned())
    }
}

impl Drop for Locked {
    fn drop(&mut self) {
        fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755)).unwrap();
    }
}
