#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use flate2::{Compression, write::GzEncoder};
use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

pub const CLAUDE: &str = ".claude/skills";
pub const AGENTS: &str = ".agents/skills";
pub const ENTER: &str = "\r";
pub const ESC: &str = "\x1b";
pub const CTRL_C: &str = "\x03";
pub const RIGHT: &str = "\x1b[C";
pub const LEFT: &str = "\x1b[D";
pub const UP: &str = "\x1b[A";
pub const DOWN: &str = "\x1b[B";
pub const SPACE: &str = " ";

pub const OFFLINE: &str = "echo 'curl: (6) Could not resolve host: github.com' >&2; exit 6";
pub const SLOW: &str =
    "echo 'curl: (28) Operation timed out after 15000 milliseconds' >&2; exit 28";
pub const BINARY_NAME: &str = "dper-stack-x86_64-linux";
pub const COMPRESSED_NAME: &str = "dper-stack-x86_64-linux.gz";
pub const CHECKSUM_NAME: &str = "dper-stack-x86_64-linux.sha256";

const SIMULATED_CURL: &str = r#"#!/bin/sh
[ -n "${SIMULATOR-}" ] || echo "$*" >> "$root/programs.log"
printf '%s\n' "$*" >> "$root/curl.log"
output= format= fail= url=
while [ $# -gt 0 ]; do
  case "$1" in
    --output) output=$2; shift ;;
    --write-out) format=$2; shift ;;
    --fail) fail=1 ;;
    --url) url=$2; shift ;;
    https://*) url=$1 ;;
    -*f*) case "$1" in --*) ;; *) fail=1 ;; esac ;;
  esac
  shift
done
respond() {
  status=$1 file=$2 location=${3-}
  if [ -n "$fail" ] && [ "$status" -ge 400 ]; then
    echo "curl: (22) The requested URL returned error: $status" >&2
    exit 22
  fi
  if [ -n "$output" ]; then cat "$file" > "$output"; else cat "$file"; fi
  case "$format" in
    *stderr*) printf '\n%s' "$status" >&2 ;;
    ?*) printf '%s %s' "$status" "$location" ;;
  esac
  exit 0
}
deliver() {
  if [ -e "$1" ]; then respond 200 "$1"; else respond 404 /dev/null; fi
}
case "$url" in
  https://github.com/dper94/dper-stack/archive/HEAD.tar.gz) . "$root/curl-skills.sh" ;;
  https://github.com/dper94/dper-stack-cli/releases/*) . "$root/curl-cli.sh" ;;
  https://raw.githubusercontent.com/dper94/dper-stack-cli/main/install.sh) deliver "$root/install.sh" ;;
  *) echo "URL inesperada: $url" >&2; exit 3 ;;
esac
"#;

pub fn binary() -> PathBuf {
    std::env::var_os("DPER_STACK_BINARY")
        .map_or_else(|| env!("CARGO_BIN_EXE_dper-stack").into(), PathBuf::from)
}

struct Simulator {
    process: Child,
    variables: [(&'static str, String); 2],
}

impl Simulator {
    fn start(root: &Path) -> Option<Self> {
        std::env::var_os("DPER_STACK_BINARY")?;
        let mut process = Command::new("bun")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/reference.ts"))
            .arg(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(process.stdout.take().unwrap()).lines();
        let mut next = || lines.next().expect("el simulador no arrancó").unwrap();
        let variables = [("HTTPS_PROXY", next()), ("NODE_EXTRA_CA_CERTS", next())];
        Some(Self { process, variables })
    }
}

impl Drop for Simulator {
    fn drop(&mut self) {
        drop(self.process.stdin.take());
        let _ = self.process.wait();
    }
}

const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Default)]
pub struct Origin {
    files: BTreeMap<String, (Vec<u8>, bool)>,
    links: Vec<String>,
}

impl Origin {
    pub fn sample() -> Self {
        Self::default()
            .file("README.md", "Mis skills")
            .file("notas/apuntes.md", "Esto no es una skill")
            .file("zeta/SKILL.md", "# Zeta\n")
            .file("alfa/SKILL.md", "# Alfa\nñandú\n")
            .file("alfa/references/guia.md", "Guía\r\n")
            .file("media/SKILL.md", "# Media\n")
            .executable("media/scripts/run.sh", "#!/bin/sh\necho hola\n")
    }

    pub fn file(mut self, path: &str, contents: &str) -> Self {
        self.files.insert(path.into(), (contents.into(), false));
        self
    }

    pub fn executable(mut self, path: &str, contents: &str) -> Self {
        self.files.insert(path.into(), (contents.into(), true));
        self
    }

    pub fn link(mut self, path: &str) -> Self {
        self.links.push(path.into());
        self
    }

    pub fn skill(&self, name: &str) -> BTreeMap<PathBuf, Vec<u8>> {
        let prefix = format!("{name}/");
        self.files
            .iter()
            .filter_map(|(path, (contents, _))| {
                Some((path.strip_prefix(&prefix)?.into(), contents.clone()))
            })
            .collect()
    }

    pub fn tarball(&self) -> Vec<u8> {
        let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        let comment = b"52 comment=06f4617275c808d958b234fb58fd64bbaefef6ad\n";
        let mut global = header(tar::EntryType::XGlobalHeader, comment.len(), 0o666);
        tar.append_data(&mut global, "pax_global_header", &comment[..])
            .unwrap();
        let root = "dper94-dper-stack-06f4617";
        let mut folder = header(tar::EntryType::Directory, 0, 0o775);
        tar.append_data(&mut folder, format!("{root}/"), &[][..])
            .unwrap();
        for (path, (contents, executable)) in &self.files {
            let mode = if *executable { 0o775 } else { 0o664 };
            let mut file = header(tar::EntryType::Regular, contents.len(), mode);
            tar.append_data(&mut file, format!("{root}/{path}"), contents.as_slice())
                .unwrap();
        }
        for path in &self.links {
            let mut link = header(tar::EntryType::Symlink, 0, 0o777);
            tar.append_link(&mut link, format!("{root}/{path}"), "/etc/passwd")
                .unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }
}

fn header(kind: tar::EntryType, size: usize, mode: u32) -> tar::Header {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(kind);
    header.set_size(size as u64);
    header.set_mode(mode);
    header
}

#[derive(Clone)]
pub struct Release {
    pub tag: String,
    pub binary: Vec<u8>,
    pub checksum: String,
    pub missing: Option<&'static str>,
}

impl Release {
    pub fn new(version: &str, binary: &[u8]) -> Self {
        let sum: String = Sha256::digest(binary)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        Self {
            tag: format!("v{version}"),
            binary: binary.to_owned(),
            checksum: format!("{sum}  {BINARY_NAME}\n"),
            missing: None,
        }
    }

    pub fn runnable(version: &str) -> Self {
        let script = format!("#!/bin/sh\necho 'dper-stack {version}'\n");
        Self::new(version, script.as_bytes())
    }
}

fn gzip(contents: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(contents).unwrap();
    encoder.finish().unwrap()
}

pub struct Sandbox {
    simulator: Option<Simulator>,
    folder: TempDir,
    evidence: PathBuf,
    program: PathBuf,
}

pub struct Run {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    pub fn all(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

impl Sandbox {
    pub fn new(task: &str, origin: &Origin) -> Self {
        Self::for_spec("001", task, origin)
    }

    pub fn for_spec(spec: &str, task: &str, origin: &Origin) -> Self {
        let folder = TempDir::new().unwrap();
        for name in ["project", "bin", "home"] {
            fs::create_dir(folder.path().join(name)).unwrap();
        }
        let run_id = std::env::var("E2E_RUN_ID").unwrap_or_else(|_| "local".into());
        let evidence = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".tmp/e2e-proof")
            .join(spec)
            .join(run_id)
            .join(task);
        fs::create_dir_all(&evidence).unwrap();
        let sandbox = Self {
            simulator: Simulator::start(folder.path()),
            folder,
            evidence,
            program: binary(),
        };
        sandbox.install_commands();
        sandbox.set_origin(origin);
        sandbox.set_release(&Release::new(env!("CARGO_PKG_VERSION"), b""));
        sandbox
    }

    pub fn root(&self) -> &Path {
        self.folder.path()
    }

    pub fn project(&self) -> PathBuf {
        self.root().join("project")
    }

    pub fn set_origin(&self, origin: &Origin) {
        self.set_tarball(&origin.tarball());
    }

    pub fn set_tarball(&self, tarball: &[u8]) {
        let path = self.root().join("origin.tar.gz");
        fs::write(&path, tarball).unwrap();
        self.set_skills_response("deliver \"$root/origin.tar.gz\"");
    }

    fn install_commands(&self) {
        let assign = format!("#!/bin/sh\nroot='{}'\n", self.root().display());
        self.add_command("curl", &SIMULATED_CURL.replace("#!/bin/sh\n", &assign));
        self.add_command(
            "gh",
            &format!("{assign}echo \"$*\" >> \"$root/gh.log\"\nexit 1\n"),
        );
    }

    pub fn add_command(&self, name: &str, script: &str) {
        let path = self.root().join("bin").join(name);
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    pub fn set_skills_response(&self, behavior: &str) {
        fs::write(self.root().join("curl-skills.sh"), behavior).unwrap();
    }

    pub fn set_release_response(&self, behavior: &str) {
        fs::write(self.root().join("curl-cli.sh"), behavior).unwrap();
    }

    pub fn set_release_with(&self, release: &Release, query: &str, download: &str) {
        let folder = self.root().join("release");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir(&folder).unwrap();
        for (name, contents) in [
            (BINARY_NAME, release.binary.as_slice()),
            (COMPRESSED_NAME, &gzip(&release.binary)),
            (CHECKSUM_NAME, release.checksum.as_bytes()),
        ] {
            if release.missing != Some(name) {
                fs::write(folder.join(name), contents).unwrap();
            }
        }
        let tag = &release.tag;
        self.set_release_response(&format!(
            "releases=https://github.com/dper94/dper-stack-cli/releases\n\
             case \"$url\" in\n\
             $releases/latest) {query}\nrespond 302 /dev/null \"$releases/tag/{tag}\" ;;\n\
             $releases/download/{tag}/{BINARY_NAME}) {download}\ndeliver \"$root/release/{BINARY_NAME}\" ;;\n\
             $releases/download/{tag}/{COMPRESSED_NAME}) {download}\ndeliver \"$root/release/{COMPRESSED_NAME}\" ;;\n\
             $releases/download/{tag}/{CHECKSUM_NAME}) deliver \"$root/release/{CHECKSUM_NAME}\" ;;\n\
             *) respond 404 /dev/null ;;\nesac\n"
        ));
    }

    pub fn set_release(&self, release: &Release) {
        self.set_release_with(release, "", "");
    }

    pub fn install_copy(&mut self) -> PathBuf {
        let program = self.root().join("programs/dper-stack");
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        let copied = Command::new("cp").arg(binary()).arg(&program).status();
        assert!(copied.unwrap().success());
        self.program = program.clone();
        program
    }

    pub fn use_program(&mut self, program: &Path) {
        self.program = program.to_owned();
    }

    pub fn curl_log(&self) -> String {
        fs::read_to_string(self.root().join("curl.log")).unwrap_or_default()
    }

    pub fn clear_curl_log(&self) {
        fs::write(self.root().join("curl.log"), "").unwrap();
    }

    pub fn assert_public_downloads(&self) {
        let log = self.curl_log();
        assert!(!log.is_empty(), "no se registró ninguna descarga");
        if self.simulator.is_some() {
            self.assert_public_requests();
        } else {
            self.assert_public_curl_calls();
        }
    }

    pub fn assert_public_curl_calls(&self) {
        let log = self.curl_log();
        assert!(!log.is_empty(), "no se registró ninguna descarga");
        for call in log.lines().filter(|call| !call.starts_with("-fsSL ")) {
            assert!(call.starts_with("--disable "), "{call}");
            assert!(
                call.contains("--proto =https --proto-redir =https"),
                "{call}"
            );
            assert!(call.contains("https://github.com/dper94/"), "{call}");
            for forbidden in [
                "api.github.com",
                "http://",
                "--header",
                "--user",
                "--netrc",
                "--insecure",
            ] {
                assert!(!call.contains(forbidden), "{call}");
            }
        }
        assert!(!self.root().join("gh.log").exists(), "ejecutó gh");
    }

    fn simulator_variables(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.simulator
            .iter()
            .flat_map(|simulator| &simulator.variables)
            .map(|(name, value)| (*name, value.as_str()))
    }

    fn assert_public_requests(&self) {
        for program in ["programs.log", "gh.log"] {
            assert!(!self.root().join(program).exists(), "ejecutó {program}");
        }
        let log = fs::read_to_string(self.root().join("github.log")).unwrap();
        for request in log.lines() {
            assert!(
                request.starts_with("GET https://github.com/dper94/"),
                "{request}"
            );
            for forbidden in ["authorization", "cookie"] {
                assert!(!request.contains(forbidden), "{request}");
            }
        }
    }

    pub fn path_variable(&self) -> String {
        format!("{}:/usr/bin:/bin", self.root().join("bin").display())
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .current_dir(self.project())
            .env_clear()
            .env("PATH", self.path_variable())
            .env("HOME", self.root().join("home"))
            .envs(self.simulator_variables())
            .stdin(Stdio::null());
        command
    }

    pub fn run(&self, args: &[&str]) -> Run {
        self.run_command(self.command(args), args)
    }

    pub fn run_command(&self, mut command: Command, args: &[&str]) -> Run {
        let output = command.output().unwrap();
        let run = Run {
            code: output.status.code(),
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
        };
        self.record(&format!(
            "$ dper-stack {}\n[salida]\n{}[errores]\n{}[código {:?}]\n",
            args.join(" "),
            run.stdout,
            run.stderr,
            run.code
        ));
        run
    }

    pub fn terminal(&self, args: &[&str]) -> Terminal {
        self.terminal_with(args, &[], (24, 80))
    }

    pub fn terminal_with(
        &self,
        args: &[&str],
        variables: &[(&str, &str)],
        size: (u16, u16),
    ) -> Terminal {
        let mut command = CommandBuilder::new(&self.program);
        command.args(args);
        command.env_clear();
        command.env("PATH", self.path_variable());
        command.env("HOME", self.root().join("home"));
        command.env("TERM", "xterm-256color");
        for (name, value) in self.simulator_variables() {
            command.env(name, value);
        }
        for (name, value) in variables {
            command.env(name, value);
        }
        command.cwd(self.project());
        Terminal::start_sized(command, size)
    }

    pub fn terminal_redirected(&self, args: &[&str], output: &Path) -> Terminal {
        let mut command = CommandBuilder::new("/bin/sh");
        command.args(["-c", "out=$1; shift; exec \"$@\" > \"$out\"", "sh"]);
        command.args([output, &self.program]);
        command.args(args);
        command.env_clear();
        command.env("PATH", self.path_variable());
        command.env("HOME", self.root().join("home"));
        command.env("TERM", "xterm-256color");
        for (name, value) in self.simulator_variables() {
            command.env(name, value);
        }
        command.cwd(self.project());
        Terminal::start(command)
    }

    pub fn record(&self, text: &str) {
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.evidence.join("transcripcion.txt"))
            .unwrap();
        writeln!(file, "{text}").unwrap();
    }

    pub fn write(&self, path: &str, contents: &str) {
        let path = self.project().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    pub fn names(&self, folder: &str) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.project().join(folder)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    pub fn exists(&self, path: &str) -> bool {
        self.project().join(path).symlink_metadata().is_ok()
    }

    pub fn assert_installed(&self, folder: &str, name: &str, origin: &Origin) {
        let installed = read_files(&self.project().join(folder).join(name));
        assert!(
            installed == origin.skill(name),
            "{folder}/{name} no coincide con el origen: {:?}",
            installed.keys()
        );
    }

    pub fn snapshot(&self) -> BTreeMap<PathBuf, String> {
        snapshot(&self.project())
    }

    pub fn assert_no_staging(&self) {
        for base in [".claude", ".agents"] {
            let names = self.names(base);
            assert!(
                !names.iter().any(|name| name.starts_with(".dper-stack-")),
                "quedan temporales en {base}: {names:?}"
            );
        }
    }
}

pub fn read_files(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    walk(folder)
        .into_iter()
        .filter(|path| path.symlink_metadata().unwrap().is_file())
        .map(|path| {
            let relative = path.strip_prefix(folder).unwrap().to_owned();
            let contents = fs::read(path).unwrap();
            (relative, contents)
        })
        .collect()
}

pub fn snapshot(folder: &Path) -> BTreeMap<PathBuf, String> {
    walk(folder)
        .into_iter()
        .map(|path| {
            let data = path.symlink_metadata().unwrap();
            let contents = if data.is_file() {
                fs::read(&path).unwrap()
            } else {
                Vec::new()
            };
            let state = format!(
                "{:o} {} {}.{} {contents:?}",
                data.mode(),
                data.ino(),
                data.mtime(),
                data.mtime_nsec()
            );
            (path, state)
        })
        .collect()
}

fn walk(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_owned()];
    while let Some(current) = pending.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                pending.push(entry.path());
            }
            found.push(entry.path());
        }
    }
    found
}

pub struct Terminal {
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    writer: Box<dyn Write + Send>,
    screen: Arc<Mutex<vt100::Parser>>,
    reader: Option<JoinHandle<()>>,
    initial_mode: String,
    pub started: Instant,
}

pub struct Finished {
    pub code: u32,
    pub text: String,
}

impl Terminal {
    pub fn start(command: CommandBuilder) -> Self {
        Self::start_sized(command, (24, 80))
    }

    fn start_sized(command: CommandBuilder, (rows, cols): (u16, u16)) -> Self {
        let size = PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        };
        let pty = native_pty_system().openpty(size).unwrap();
        let initial_mode = format!("{:?}", pty.master.get_termios());
        let started = Instant::now();
        let child = pty.slave.spawn_command(command).unwrap();
        drop(pty.slave);

        let mut output = pty.master.try_clone_reader().unwrap();
        let writer = pty.master.take_writer().unwrap();
        let screen = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 2000)));
        let shared = Arc::clone(&screen);
        let reader = thread::spawn(move || {
            let mut buffer = [0; 4096];
            while let Ok(count) = output.read(&mut buffer) {
                if count == 0 {
                    break;
                }
                shared.lock().unwrap().process(&buffer[..count]);
            }
        });
        Self {
            master: pty.master,
            child,
            writer,
            screen,
            reader: Some(reader),
            initial_mode,
            started,
        }
    }

    pub fn screen(&self) -> String {
        self.screen.lock().unwrap().screen().contents()
    }

    pub fn resize(&self, rows: u16, cols: u16) {
        let mut parser = self.screen.lock().unwrap();
        parser.screen_mut().set_size(rows, cols);
        let size = PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        };
        self.master.resize(size).unwrap();
    }

    pub fn colors(&self, rows: std::ops::Range<u16>) -> BTreeMap<(u16, u16), vt100::Color> {
        let parser = self.screen.lock().unwrap();
        let screen = parser.screen();
        let (_, columns) = screen.size();
        rows.flat_map(|row| (0..columns).map(move |column| (row, column)))
            .filter_map(|(row, column)| {
                let cell = screen.cell(row, column)?;
                let visible = !cell.contents().trim().is_empty();
                visible.then(|| ((row, column), cell.fgcolor()))
            })
            .collect()
    }

    pub fn wait_until(&self, what: &str, condition: impl Fn(&str) -> bool) -> String {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let screen = self.screen();
            assert!(!screen.contains("? ¿"), "símbolo de más:\n{screen}");
            if condition(&screen) {
                return screen;
            }
            assert!(
                Instant::now() < deadline,
                "no apareció: {what}\n--- pantalla ---\n{screen}"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn wait_for(&self, text: &str) -> String {
        self.wait_until(text, |screen| screen.contains(text))
    }

    pub fn send(&mut self, keys: &str) {
        self.writer.write_all(keys.as_bytes()).unwrap();
        self.writer.flush().unwrap();
    }

    pub fn move_to(&mut self, option: &str) {
        for _ in 0..30 {
            let line = self.cursor_line();
            if line.contains(option) {
                return;
            }
            self.send(DOWN);
            self.wait_until("el cursor se mueve", |screen| cursor_line(screen) != line);
        }
        panic!("no se encontró la opción {option}\n{}", self.screen());
    }

    pub fn choose(&mut self, option: &str) {
        self.move_to(option);
        self.send(ENTER);
    }

    pub fn toggle(&mut self, option: &str) {
        self.move_to(option);
        let line = self.cursor_line();
        self.send(SPACE);
        self.wait_until("cambia la casilla", |screen| cursor_line(screen) != line);
    }

    pub fn accept_all_tools(&mut self) {
        self.wait_until("las herramientas sin marcar", |screen| {
            screen.contains("¿Para qué herramientas?")
                && screen.contains("[ ] claude")
                && !screen.contains("[x]")
        });
        self.send(RIGHT);
        self.wait_until("las herramientas marcadas", |screen| {
            screen.contains("[x] claude") && !screen.contains("[ ]")
        });
        self.send(ENTER);
    }

    fn cursor_line(&self) -> String {
        cursor_line(&self.wait_until("el cursor", |screen| !cursor_line(screen).is_empty()))
    }

    pub fn finish(mut self) -> Finished {
        let deadline = Instant::now() + TIMEOUT;
        let code = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status.exit_code();
            }
            if Instant::now() > deadline {
                let _ = self.child.kill();
                panic!("el programa no terminó\n{}", self.screen());
            }
            thread::sleep(Duration::from_millis(5));
        };
        let final_mode = format!("{:?}", self.master.get_termios());
        self.reader.take().unwrap().join().unwrap();
        assert_eq!(
            self.initial_mode, final_mode,
            "la terminal no volvió a su estado normal"
        );
        {
            let parser = self.screen.lock().unwrap();
            let screen = parser.screen();
            assert!(!screen.alternate_screen(), "no volvió a la pantalla normal");
            assert!(!screen.hide_cursor(), "el cursor quedó oculto");
        }
        Finished {
            code,
            text: self.full_text(),
        }
    }

    fn full_text(&self) -> String {
        let mut parser = self.screen.lock().unwrap();
        let screen = parser.screen_mut();
        screen.set_scrollback(usize::MAX);
        let hidden = screen.scrollback();
        let mut lines = Vec::new();
        for offset in (1..=hidden).rev() {
            screen.set_scrollback(offset);
            lines.extend(screen.rows(0, 80).next());
        }
        screen.set_scrollback(0);
        lines.extend(screen.rows(0, 80));
        lines.join("\n").trim_end().to_owned()
    }
}

fn cursor_line(screen: &str) -> String {
    let lines: Vec<&str> = screen.lines().collect();
    let Some((question, start)) = lines
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, line)| !line.contains("> ¿"))
        .find_map(|(index, line)| Some((index, line.find('¿')?)))
    else {
        return String::new();
    };
    lines[question..]
        .iter()
        .filter_map(|line| line.get(start..))
        .find(|line| line.starts_with("> "))
        .map(str::to_owned)
        .unwrap_or_default()
}

pub struct Locked(PathBuf);

impl Locked {
    pub fn new(path: &Path) -> Self {
        fs::set_permissions(path, fs::Permissions::from_mode(0o555)).unwrap();
        Self(path.to_owned())
    }
}

impl Drop for Locked {
    fn drop(&mut self) {
        fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755)).unwrap();
    }
}
