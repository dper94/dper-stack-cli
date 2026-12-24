mod support;

use std::fs;
use std::io::Write;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::CommandBuilder;
use support::{
    BINARY_NAME, CHECKSUM_NAME, CTRL_C, Locked, OFFLINE, Origin, Release, Run, Sandbox, Terminal,
    read_files, snapshot,
};

const README: &str = include_str!("../README.md");
const SCRIPT: &str = include_str!("../install.sh");
const SHELLS: [&str; 2] = ["dash", "bash"];
const TOOLS: [&str; 10] = [
    "uname",
    "curl",
    "sha256sum",
    "mktemp",
    "mkdir",
    "chmod",
    "mv",
    "rm",
    "grep",
    "tail",
];
const POSIX_LINE: &str = r#"export PATH="$HOME/.local/bin:$PATH""#;
const FISH_LINE: &str = r#"set -gx PATH "$HOME/.local/bin" $PATH"#;

struct Computer {
    sandbox: Sandbox,
}

impl Computer {
    fn new(task: &str, shell: &str) -> Self {
        let sandbox = Sandbox::for_spec("004", task, &Origin::sample());
        sandbox.record(&format!("# Intérprete: {shell}"));
        fs::write(sandbox.root().join("install.sh"), SCRIPT).unwrap();
        sandbox.add_command("sh", &format!("#!/bin/sh\nexec /usr/bin/{shell} \"$@\"\n"));
        sandbox.set_release(&Release::runnable("99.0.0"));
        Self { sandbox }
    }

    fn home(&self) -> PathBuf {
        self.sandbox.root().join("home")
    }

    fn folder(&self) -> PathBuf {
        self.home().join(".local/bin")
    }

    fn program(&self) -> PathBuf {
        self.folder().join("dper-stack")
    }

    fn ready_path(&self) -> String {
        format!(
            "{}:{}",
            self.folder().display(),
            self.sandbox.path_variable()
        )
    }

    fn install_old(&self) {
        fs::create_dir_all(self.folder()).unwrap();
        fs::write(self.program(), Release::runnable("1.0.0").binary).unwrap();
        fs::set_permissions(self.program(), fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn sh(&self, script: &str, variables: &[(&str, &str)]) -> Run {
        let mut command = Command::new(self.sandbox.root().join("bin/sh"));
        command
            .args(["-c", script])
            .current_dir(self.sandbox.project())
            .env_clear()
            .env("PATH", self.sandbox.path_variable())
            .env("HOME", self.home())
            .env("SHELL", "/bin/bash")
            .envs(variables.iter().copied())
            .stdin(Stdio::null());
        self.sandbox.record(&format!("{variables:?}"));
        self.sandbox.run_command(command, &["(sh)", script])
    }

    fn install(&self, variables: &[(&str, &str)]) -> Run {
        self.sh(install_command(), variables)
    }

    fn assert_no_leftovers(&self) {
        let Ok(entries) = fs::read_dir(self.folder()) else {
            return;
        };
        for entry in entries {
            let name = entry.unwrap().file_name().into_string().unwrap();
            assert!(!name.starts_with(".dper-stack-"), "queda {name}");
        }
    }
}

fn install_command() -> &'static str {
    README
        .lines()
        .find(|line| line.starts_with("curl ") && line.ends_with("/install.sh | sh"))
        .expect("el README no tiene el comando de instalación")
}

fn version_of(program: &Path) -> String {
    let output = Command::new(program).arg("--version").output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn t04_install() {
    assert_eq!(
        install_command(),
        "curl -fsSL https://raw.githubusercontent.com/dper94/dper-stack-cli/main/install.sh | sh"
    );
    assert!(!SCRIPT.contains("sudo"));
    for shell in SHELLS {
        let computer = Computer::new("T-04", shell);
        let path = computer.ready_path();
        let program = computer.program();

        for version in ["99.0.0", "100.2.3"] {
            let release = Release::runnable(version);
            computer.sandbox.set_release(&release);
            let run = computer.install(&[("PATH", &path)]);
            assert_eq!(run.code, Some(0), "{shell}: {}", run.all());
            let result = format!("dper-stack {version} instalado en {}", program.display());
            assert!(run.stdout.contains(&result), "{}", run.stdout);
            assert_eq!(run.stderr, "", "{shell}");
            assert_eq!(version_of(&program), format!("dper-stack {version}"));
            assert_eq!(fs::metadata(&program).unwrap().mode() & 0o777, 0o755);
            let files = read_files(&computer.home());
            assert_eq!(files.len(), 1, "{:?}", files.keys());
            assert!(files[Path::new(".local/bin/dper-stack")] == release.binary);
        }
        assert!(computer.sandbox.snapshot().is_empty());
        computer.sandbox.assert_public_downloads();
    }
}

#[test]
fn t05_rejected_install() {
    for shell in SHELLS {
        let computer = Computer::new("T-05", shell);
        computer.install_old();
        let path = computer.ready_path();
        let before = snapshot(&computer.home());
        let old = fs::read(computer.program()).unwrap();
        let check = |case: &str, run: &Run, expected: &str| {
            assert_eq!(run.code, Some(1), "{shell}, {case}: {}", run.all());
            assert!(run.stderr.contains(expected), "{case}: {}", run.stderr);
            assert!(fs::read(computer.program()).unwrap() == old, "{case}");
            assert_eq!(read_files(&computer.home()).len(), 1, "{case}");
        };

        for (system, machine) in [("Darwin", "arm64"), ("Linux", "aarch64")] {
            let script = format!(
                "#!/bin/sh\nif [ \"$1\" = -s ]; then echo {system}; else echo {machine}; fi\n"
            );
            computer.sandbox.add_command("uname", &script);
            let run = computer.install(&[("PATH", &path)]);
            check("plataforma", &run, &format!("{system} {machine}"));
            assert!(run.stderr.contains("Linux x86_64"));
            assert!(snapshot(&computer.home()) == before);
        }
        fs::remove_file(computer.sandbox.root().join("bin/uname")).unwrap();

        for missing in TOOLS {
            let tools = computer
                .sandbox
                .root()
                .join(format!("herramientas-{missing}"));
            fs::create_dir(&tools).unwrap();
            for tool in TOOLS
                .iter()
                .chain(&["cat"])
                .filter(|tool| **tool != missing)
            {
                let source = if *tool == "curl" {
                    computer.sandbox.root().join("bin/curl")
                } else {
                    Path::new("/usr/bin").join(tool)
                };
                symlink(source, tools.join(tool)).unwrap();
            }
            let script = format!(". '{}/install.sh'", computer.sandbox.root().display());
            let run = computer.sh(&script, &[("PATH", tools.to_str().unwrap())]);
            check(missing, &run, &format!("hace falta «{missing}»"));
            assert!(snapshot(&computer.home()) == before, "{missing}");
        }

        let release = Release::runnable("99.0.0");
        for checksum in [Release::runnable("98.0.0").checksum, String::new()] {
            let mut corrupt = release.clone();
            corrupt.checksum = checksum;
            computer.sandbox.set_release(&corrupt);
            let run = computer.install(&[("PATH", &path)]);
            check("suma", &run, "la descarga no es válida");
        }
        for missing in [BINARY_NAME, CHECKSUM_NAME] {
            let mut incomplete = release.clone();
            incomplete.missing = Some(missing);
            computer.sandbox.set_release(&incomplete);
            let run = computer.install(&[("PATH", &path)]);
            check(missing, &run, "GitHub no tiene disponible");
        }
        for (query, download) in [(OFFLINE, ""), ("", OFFLINE)] {
            computer.sandbox.set_release_with(&release, query, download);
            let run = computer.install(&[("PATH", &path)]);
            check("sin red", &run, "Revisa tu conexión");
        }
        let without_releases = "respond 302 /dev/null \"${url%/latest}\"";
        computer.sandbox.set_release_response(without_releases);
        let run = computer.install(&[("PATH", &path)]);
        check("sin releases", &run, "todavía no hay ninguna versión");
        for tag in ["nightly", "v1.2", "v1.2.3-beta", "v1.2.3/../x"] {
            let mut strange = release.clone();
            strange.tag = tag.to_owned();
            computer.sandbox.set_release(&strange);
            let run = computer.install(&[("PATH", &path)]);
            check(tag, &run, "no se pudo reconocer");
        }

        computer.sandbox.set_release(&release);
        let locked = Locked::new(&computer.folder());
        let run = computer.install(&[("PATH", &path)]);
        drop(locked);
        let folder = computer.folder().display().to_string();
        check("sin permiso", &run, &folder);
        computer.assert_no_leftovers();

        fs::remove_file(computer.program()).unwrap();
        fs::create_dir(computer.program()).unwrap();
        let run = computer.install(&[("PATH", &path)]);
        assert_eq!(run.code, Some(1), "{}", run.all());
        assert!(run.stderr.contains("es una carpeta"), "{}", run.stderr);
        assert_eq!(fs::read_dir(computer.program()).unwrap().count(), 0);
        computer.assert_no_leftovers();
    }
}

#[test]
fn t06_interruption() {
    let mut script = b"#!/bin/sh\necho 'dper-stack 99.0.0'\nexit 0\n".to_vec();
    script.resize(8 * 1024 * 1024, b'#');
    let release = Release::new("99.0.0", &script);
    for shell in SHELLS {
        let computer = Computer::new("T-06", shell);
        computer.install_old();
        let before = snapshot(&computer.home());
        computer
            .sandbox
            .set_release_with(&release, "", "exec sleep 30");
        let mut command = CommandBuilder::new(computer.sandbox.root().join("bin/sh"));
        command.arg(computer.sandbox.root().join("install.sh"));
        command.env_clear();
        command.env("PATH", computer.ready_path());
        command.env("HOME", computer.home());
        let mut terminal = Terminal::start(command);
        let deadline = Instant::now() + Duration::from_secs(20);
        while !computer
            .sandbox
            .curl_log()
            .contains(&format!("/{BINARY_NAME}\n"))
        {
            assert!(Instant::now() < deadline, "no empezó la descarga");
            thread::sleep(Duration::from_millis(5));
        }
        terminal.send(CTRL_C);
        let end = terminal.finish();
        computer.sandbox.record(&end.text);
        assert_eq!(end.code, 130, "{shell}: {}", end.text);
        assert!(end.text.contains("Instalación cancelada"), "{}", end.text);
        assert!(!end.text.contains("Error"), "{}", end.text);
        computer.assert_no_leftovers();
        let after = snapshot(&computer.home());
        assert_eq!(after.len(), before.len());
        assert_eq!(version_of(&computer.program()), "dper-stack 1.0.0");

        computer.sandbox.set_release(&release);
        let mut kept = 0;
        for delay in [0, 2, 5, 10, 20, 30, 40, 60, 80, 120] {
            computer.install_old();
            let old = fs::read(computer.program()).unwrap();
            let mut child = Command::new(format!("/usr/bin/{shell}"))
                .arg(computer.sandbox.root().join("install.sh"))
                .env_clear()
                .env("PATH", computer.ready_path())
                .env("HOME", computer.home())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            thread::sleep(Duration::from_millis(delay));
            child.kill().unwrap();
            child.wait().unwrap();
            thread::sleep(Duration::from_millis(50));
            let contents = fs::read(computer.program()).unwrap();
            assert!(contents == old || contents == script, "programa a medias");
            let version = version_of(&computer.program());
            computer
                .sandbox
                .record(&format!("SIGKILL a los {delay} ms: queda {version}"));
            kept += usize::from(contents == old);
        }
        assert!(kept > 0, "SIGKILL nunca llegó a tiempo");
        assert_truncated_script_does_nothing(shell);
    }
}

fn assert_truncated_script_does_nothing(shell: &str) {
    let computer = Computer::new("T-06", shell);
    let end = SCRIPT.trim_end().len();
    assert!(SCRIPT.trim_end().ends_with("\n}"));
    let workers = 8;
    thread::scope(|scope| {
        for worker in 0..workers {
            let computer = &computer;
            scope.spawn(move || {
                for length in (worker..end).step_by(workers) {
                    let mut child = Command::new(format!("/usr/bin/{shell}"))
                        .env_clear()
                        .env("PATH", computer.ready_path())
                        .env("HOME", computer.home())
                        .stdin(Stdio::piped())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .unwrap();
                    let mut stdin = child.stdin.take().unwrap();
                    let _ = stdin.write_all(&SCRIPT.as_bytes()[..length]);
                    drop(stdin);
                    child.wait().unwrap();
                }
            });
        }
    });
    assert_eq!(computer.sandbox.curl_log(), "", "un script cortado actuó");
    assert!(snapshot(&computer.home()).is_empty());
    computer
        .sandbox
        .record(&format!("{end} cortes de install.sh sin efecto"));
}

#[test]
fn t07_path_added() {
    let cases = [
        ("/bin/bash", None, ".bashrc", POSIX_LINE),
        ("/usr/bin/zsh", None, ".zshrc", POSIX_LINE),
        ("/usr/bin/zsh", Some("ZDOTDIR"), "otra/.zshrc", POSIX_LINE),
        ("/usr/bin/fish", None, ".config/fish/config.fish", FISH_LINE),
        (
            "/usr/bin/fish",
            Some("XDG_CONFIG_HOME"),
            "otra/fish/config.fish",
            FISH_LINE,
        ),
    ];
    for shell in SHELLS {
        for (user_shell, variable, file, line) in cases {
            for (previous, separator) in [
                (None, ""),
                (Some("alias ll='ls -l'\n"), ""),
                (Some("alias ll='ls -l'"), "\n"),
            ] {
                let computer = Computer::new("T-07", shell);
                let path = computer.home().join(file);
                if let Some(previous) = previous {
                    fs::create_dir_all(path.parent().unwrap()).unwrap();
                    fs::write(&path, previous).unwrap();
                }
                let other = computer.home().join("otra").display().to_string();
                let mut variables = vec![("SHELL", user_shell)];
                variables.extend(variable.map(|name| (name, other.as_str())));

                let run = computer.install(&variables);
                assert_eq!(run.code, Some(0), "{}", run.all());
                assert!(run.stdout.contains(&path.display().to_string()));
                assert!(run.stdout.contains("Abre otra terminal"));
                let expected = format!("{}{separator}{line}\n", previous.unwrap_or_default());
                assert_eq!(fs::read_to_string(&path).unwrap(), expected);

                let again = computer.install(&variables);
                assert_eq!(again.code, Some(0), "{}", again.all());
                assert!(again.stdout.contains("Abre otra terminal"));
                assert_eq!(fs::read_to_string(&path).unwrap(), expected);
                assert_eq!(read_files(&computer.home()).len(), 2);

                if line == POSIX_LINE {
                    let mut command = Command::new(user_shell);
                    command
                        .args(["-i", "-c", "command -v dper-stack"])
                        .env_clear()
                        .env("PATH", "/usr/bin:/bin")
                        .env("HOME", computer.home())
                        .envs(variables.iter().copied());
                    let found = command.output().unwrap();
                    let found = String::from_utf8(found.stdout).unwrap();
                    assert_eq!(found.trim(), computer.program().display().to_string());
                }
            }
        }
    }
}

#[test]
fn t08_path_untouched() {
    for shell in SHELLS {
        let manual = |variables: &[(&str, &str)], expected: &[&str]| {
            let computer = Computer::new("T-08", shell);
            let config = computer.home().join(".bashrc");
            fs::write(&config, "alias ll='ls -l'\n").unwrap();
            fs::set_permissions(&config, fs::Permissions::from_mode(0o444)).unwrap();
            let run = computer.install(variables);
            assert_eq!(run.code, Some(0), "{}", run.all());
            let folder = computer.folder().display().to_string();
            for text in expected.iter().chain(&[folder.as_str(), "al PATH"]) {
                assert!(run.stderr.contains(text), "{}", run.stderr);
            }
            assert_eq!(fs::read_to_string(&config).unwrap(), "alias ll='ls -l'\n");
            assert_eq!(read_files(&computer.home()).len(), 2);
            assert_eq!(version_of(&computer.program()), "dper-stack 99.0.0");
        };
        manual(&[("SHELL", "/bin/ksh")], &[]);
        manual(&[("SHELL", "")], &[]);
        manual(&[("DPER_STACK_NO_MODIFY_PATH", "1")], &[POSIX_LINE]);
        manual(&[], &["No se ha podido modificar", POSIX_LINE]);

        let computer = Computer::new("T-08", shell);
        let other = computer.sandbox.root().join("bin/dper-stack");
        computer
            .sandbox
            .add_command("dper-stack", "#!/bin/sh\necho otra\n");
        let behind = format!(
            "{}:{}",
            computer.sandbox.path_variable(),
            computer.folder().display()
        );
        for variables in [
            &[("PATH", behind.as_str())][..],
            &[("DPER_STACK_NO_MODIFY_PATH", "1")],
        ] {
            let run = computer.install(variables);
            assert_eq!(run.code, Some(0), "{}", run.all());
            let warning = format!("otra copia en {}", other.display());
            assert!(run.stderr.contains(&warning), "{}", run.stderr);
            assert!(run.stderr.contains("se ejecutará esa"));
        }
        let first = computer.ready_path();
        let run = computer.install(&[("PATH", &first)]);
        assert_eq!(run.stderr, "", "avisó sin motivo");
    }
}

fn uninstall_commands() -> Vec<&'static str> {
    README
        .lines()
        .filter(|line| line.starts_with("rm ~/.local") || line.starts_with("sed -i "))
        .collect()
}

#[test]
fn t09_readme() {
    let commands = uninstall_commands();
    assert_eq!(commands.len(), 4, "{commands:?}");
    let previous = "alias ll='ls -l'\nexport PATH=\"$HOME/otra:$PATH\"\n";
    for (user_shell, file) in [
        ("bash", ".bashrc"),
        ("zsh", ".zshrc"),
        ("fish", ".config/fish/config.fish"),
    ] {
        let computer = Computer::new("T-09", "dash");
        let path = computer.home().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, previous).unwrap();
        let installed = computer.install(&[("SHELL", user_shell)]);
        assert_eq!(installed.code, Some(0), "{}", installed.all());
        assert_ne!(fs::read_to_string(&path).unwrap(), previous);
        for command in &commands {
            if command.starts_with("rm ") || command.ends_with(&format!("~/{file}")) {
                let run = computer.sh(command, &[]);
                assert_eq!(run.code, Some(0), "{}", run.all());
            }
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), previous);
        assert_eq!(read_files(&computer.home()).len(), 1);
    }

    for text in [
        "Linux x86_64",
        "dper-stack update",
        "repitiendo el de instalación",
        "~/.bashrc",
        "~/.zshrc",
        "~/.config/fish/config.fish",
        "DPER_STACK_NO_MODIFY_PATH=1",
        "La versión `0.6.0` y las anteriores necesitan",
        "Solo este paso necesita `gh`",
        "cargo uninstall dper-stack",
        "./scripts/publish.sh",
    ] {
        assert!(README.contains(text), "el README no explica «{text}»");
    }
    for document in [README, include_str!("../AGENTS.md")] {
        assert!(document.contains("dper94/dper-stack"));
        assert!(!document.contains("repositorio privado"));
    }
}

#[test]
#[ignore = "necesita red, Docker y la versión publicada"]
fn feature() {
    let sandbox = Sandbox::for_spec("004", "feature", &Origin::default());
    let shared = sandbox.root().join("compartida");
    fs::create_dir(&shared).unwrap();
    let journey = format!(
        r#"set -eux
! command -v gh
! command -v cargo
start=$(date +%s%N)
{install}
elapsed=$(( ($(date +%s%N) - start) / 1000000 ))
echo "instalado en $elapsed ms"
test "$elapsed" -lt 15000
new_shell() {{ bash -i -c "$1"; }}
test "$(new_shell 'command -v dper-stack')" = "$HOME/.local/bin/dper-stack"
test "$(new_shell 'dper-stack --version')" = "dper-stack {version}"
mkdir proyecto
cd proyecto
new_shell 'dper-stack list' > ../skills
grep -qx idea-to-spec ../skills
new_shell 'dper-stack install --all'
test -s .claude/skills/idea-to-spec/SKILL.md
test -s .agents/skills/idea-to-spec/SKILL.md
new_shell 'dper-stack update' | grep 'No hay ninguna versión más nueva'
new_shell 'dper-stack remove --all --yes'
test ! -e .claude/skills/idea-to-spec
{install}
test "$(grep -c '.local/bin:' ~/.bashrc)" = 1
{uninstall}
test ! -e ~/.local/bin/dper-stack
cmp ~/.bashrc /etc/skel/.bashrc
echo RECORRIDO COMPLETO
"#,
        install = install_command(),
        version = env!("CARGO_PKG_VERSION"),
        uninstall = uninstall_commands()
            .into_iter()
            .filter(|command| command.starts_with("rm ") || command.ends_with("~/.bashrc"))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    fs::write(shared.join("recorrido.sh"), journey).unwrap();
    let prepare = "set -e
apt-get update -qq
apt-get install -y -qq curl ca-certificates > /dev/null 2>&1
useradd --create-home --shell /bin/bash ana
cp /compartida/recorrido.sh /home/ana/
chown ana /home/ana/recorrido.sh
su - ana -c 'bash recorrido.sh' 2>&1";
    let mut command = Command::new("docker");
    command
        .args(["run", "--rm", "--volume"])
        .arg(format!("{}:/compartida:ro", shared.display()))
        .args(["debian:stable-slim", "bash", "-c", prepare]);
    let run = sandbox.run_command(command, &["(docker)"]);
    assert_eq!(run.code, Some(0), "{}", run.all());
    assert!(run.stdout.contains("RECORRIDO COMPLETO"), "{}", run.all());
}
