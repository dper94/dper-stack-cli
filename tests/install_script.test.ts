import { expect, test } from "bun:test";
import { chmodSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { Computer, INSTALL_COMMAND, INSTALLER, SHELLS } from "./support/computer.ts";
import {
  COMPRESSED_NAME,
  RELEASES_URL,
  buildRelease,
  readFiles,
  runnableRelease,
  snapshot,
} from "./support/sandbox.ts";
import { KEYS, Terminal } from "./support/terminal.ts";

const POSIX_LINE = 'export PATH="$HOME/.local/bin:$PATH"';
const FISH_LINE = 'set -gx PATH "$HOME/.local/bin" $PATH';
const COMPRESSED_URL = `${RELEASES_URL}/download/v99.0.0/${COMPRESSED_NAME}`;

test.each(SHELLS)("instala y reinstala la última versión con %s", async (shell) => {
  expect(INSTALL_COMMAND).toBe(
    "curl -fsSL https://raw.githubusercontent.com/dper94/dper-stack-cli/main/install.sh | sh",
  );
  expect(INSTALLER).not.toContain("sudo");
  using computer = await Computer.create("T-15", shell);
  for (const version of ["99.0.0", "100.2.3"]) {
    computer.sandbox.setRelease(runnableRelease(version));
    const run = await computer.install({ PATH: computer.readyPath });
    expect(run.stderr).toBe("");
    expect(run.code).toBe(0);
    expect(run.stdout).toContain(`dper-stack ${version} instalado en ${computer.program}`);
    expect(computer.installedVersion()).toBe(`dper-stack ${version}`);
    expect(statSync(computer.program).mode & 0o777).toBe(0o755);
    expect(readFiles(computer.home)).toEqual(
      new Map([[".local/bin/dper-stack", `#!/bin/sh\necho 'dper-stack ${version}'\n`]]),
    );
  }
  expect(computer.sandbox.snapshot().size).toBe(0);
  const { requests } = computer.sandbox.github;
  expect(requests.length).toBeGreaterThan(0);
  for (const { url, headers } of requests) {
    expect(url).toMatch(/^https:\/\/(github|raw\.githubusercontent)\.com\/dper94\//);
    expect(url).not.toEndWith("/dper-stack-x86_64-linux");
    expect(headers.has("authorization") || headers.has("cookie")).toBe(false);
  }
});

function paddedProgram(version: string): Buffer {
  const start = `#!/bin/sh\necho 'dper-stack ${version}'\nexit 0\n`;
  return Buffer.concat([Buffer.from(start), Buffer.alloc(8 * 1024 * 1024, "#")]);
}

test.each(SHELLS)("una interrupción conserva un programa completo con %s", async (shell) => {
  using computer = await Computer.create("T-15", shell);
  computer.installOld();
  const before = snapshot(computer.home);
  computer.sandbox.setAnswer(COMPRESSED_URL, { kind: "hang", partial: Buffer.alloc(1000) });
  using terminal = new Terminal([join(computer.sandbox.root, "bin/sh"), computer.script], {
    cwd: computer.sandbox.project,
    env: { ...computer.environment, PATH: computer.readyPath },
  });
  await terminal.waitUntil("empieza la descarga", () =>
    computer.sandbox.github.requests.some(({ url }) => url === COMPRESSED_URL),
  );
  terminal.send(KEYS.interrupt);
  const { code, text } = await terminal.finish();
  expect(code).toBe(130);
  expect(text).toContain("Instalación cancelada");
  expect(text).not.toContain("Error");
  expect(computer.leftovers()).toEqual([]);
  expect([...snapshot(computer.home).keys()]).toEqual([...before.keys()]);
  expect(computer.installedVersion()).toBe("dper-stack 1.0.0");

  const program = paddedProgram("99.0.0");
  computer.sandbox.setRelease(buildRelease("99.0.0", program));
  let kept = 0;
  for (const delay of [0, 5, 20, 40, 60, 80, 100, 120, 150, 200, 300]) {
    computer.installOld();
    const old = readFileSync(computer.program);
    const child = Bun.spawn([`/usr/bin/${shell}`, computer.script], {
      env: { ...computer.environment, PATH: computer.readyPath },
      stdio: ["ignore", "ignore", "ignore"],
    });
    await Bun.sleep(delay);
    child.kill("SIGKILL");
    await child.exited;
    await Bun.sleep(50);
    const contents = readFileSync(computer.program);
    const isOld = contents.equals(old);
    expect(isOld || contents.equals(program)).toBe(true);
    computer.sandbox.record(`SIGKILL a los ${String(delay)} ms: ${computer.installedVersion()}`);
    if (isOld) kept++;
  }
  expect(kept).toBeGreaterThan(0);
});

test.each(SHELLS)("un script cortado no hace nada con %s", async (shell) => {
  using computer = await Computer.create("T-15", shell);
  const script = Buffer.from(INSTALLER.trimEnd());
  expect(INSTALLER.trimEnd()).toEndWith("\n}");
  const workers = 8;
  await Promise.all(
    Array.from({ length: workers }, async (_, worker) => {
      for (let length = worker; length < script.length; length += workers) {
        const child = Bun.spawn([`/usr/bin/${shell}`], {
          env: { ...computer.environment, PATH: computer.readyPath },
          stdio: [script.subarray(0, length), "ignore", "ignore"],
        });
        await child.exited;
      }
    }),
  );
  expect(computer.sandbox.github.requests).toEqual([]);
  expect(snapshot(computer.home).size).toBe(0);
  computer.sandbox.record(`${String(script.length)} cortes de install.sh sin efecto`);
});

const CONFIGURATIONS = [
  { userShell: "/bin/bash", variable: undefined, file: ".bashrc", line: POSIX_LINE },
  { userShell: "/usr/bin/zsh", variable: undefined, file: ".zshrc", line: POSIX_LINE },
  { userShell: "/usr/bin/zsh", variable: "ZDOTDIR", file: "otra/.zshrc", line: POSIX_LINE },
  {
    userShell: "/usr/bin/fish",
    variable: undefined,
    file: ".config/fish/config.fish",
    line: FISH_LINE,
  },
  {
    userShell: "/usr/bin/fish",
    variable: "XDG_CONFIG_HOME",
    file: "otra/fish/config.fish",
    line: FISH_LINE,
  },
];

const PREVIOUS = [
  { previous: undefined, separator: "" },
  { previous: "alias ll='ls -l'\n", separator: "" },
  { previous: "alias ll='ls -l'", separator: "\n" },
];

test.each(SHELLS)("añade la carpeta al PATH una sola vez con %s", async (shell) => {
  for (const { userShell, variable, file, line } of CONFIGURATIONS) {
    for (const { previous, separator } of PREVIOUS) {
      using computer = await Computer.create("T-15", shell);
      const path = join(computer.home, file);
      if (previous !== undefined) {
        mkdirSync(dirname(path), { recursive: true });
        writeFileSync(path, previous);
      }
      const variables: Record<string, string> = { SHELL: userShell };
      if (variable !== undefined) variables[variable] = join(computer.home, "otra");
      const expected = `${previous ?? ""}${separator}${line}\n`;

      const run = await computer.install(variables);
      expect(run.code).toBe(0);
      expect(run.stdout).toContain(path);
      expect(run.stdout).toContain("Abre otra terminal");
      expect(readFileSync(path, "utf8")).toBe(expected);

      const again = await computer.install(variables);
      expect(again.code).toBe(0);
      expect(again.stdout).toContain("Abre otra terminal");
      expect(readFileSync(path, "utf8")).toBe(expected);
      expect(readFiles(computer.home).size).toBe(2);

      if (line !== POSIX_LINE) continue;
      const found = Bun.spawnSync([userShell, "-i", "-c", "command -v dper-stack"], {
        env: { PATH: "/usr/bin:/bin", HOME: computer.home, ...variables },
      });
      expect(found.stdout.toString().trim()).toBe(computer.program);
    }
  }
});

test.each(SHELLS)(
  "respeta la configuración que no puede o no debe cambiar con %s",
  async (shell) => {
    for (const [variables, expected] of [
      [{ SHELL: "/bin/ksh" }, []],
      [{ SHELL: "" }, []],
      [{ DPER_STACK_NO_MODIFY_PATH: "1" }, [POSIX_LINE]],
      [{}, ["No se ha podido modificar", POSIX_LINE]],
    ] satisfies [Record<string, string>, string[]][]) {
      using computer = await Computer.create("T-15", shell);
      const config = join(computer.home, ".bashrc");
      writeFileSync(config, "alias ll='ls -l'\n");
      chmodSync(config, 0o444);
      const run = await computer.install(variables);
      expect(run.code).toBe(0);
      for (const text of [...expected, computer.folder, "al PATH"]) {
        expect(run.stderr).toContain(text);
      }
      expect(readFileSync(config, "utf8")).toBe("alias ll='ls -l'\n");
      expect(readFiles(computer.home).size).toBe(2);
      expect(computer.installedVersion()).toBe("dper-stack 99.0.0");
    }

    using computer = await Computer.create("T-15", shell);
    computer.sandbox.addCommand("dper-stack", "#!/bin/sh\necho otra\n");
    for (const variables of [
      { PATH: `${computer.path}:${computer.folder}` },
      { DPER_STACK_NO_MODIFY_PATH: "1" },
    ]) {
      const run = await computer.install(variables);
      expect(run.code).toBe(0);
      expect(run.stderr).toContain(`otra copia en ${computer.sandbox.root}/bin/dper-stack`);
      expect(run.stderr).toContain("se ejecutará esa");
    }
    expect((await computer.install({ PATH: computer.readyPath })).stderr).toBe("");
  },
);
