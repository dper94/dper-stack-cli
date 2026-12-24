import { expect, test } from "bun:test";
import { randomUUID } from "node:crypto";
import { appendFileSync } from "node:fs";
import { join } from "node:path";
import manifest from "../../package.json" with { type: "json" };
import { INSTALL_COMMAND, UNINSTALL_COMMANDS } from "../support/computer.ts";
import { PROGRAM_NAME, RELEASES_URL, evidenceFolder } from "../support/sandbox.ts";
import { KEYS, Terminal } from "../support/terminal.ts";

const CURRENT = manifest.version;
const PREPARE = `set -e
apt-get update -qq
apt-get install -y -qq curl ca-certificates >/dev/null 2>&1
useradd --create-home --shell /bin/bash ana
su - ana -c 'mkdir proyecto'`;

const evidence = join(evidenceFolder("feature"), "transcripcion.txt");

class Container implements Disposable {
  readonly #name = `dper-stack-${randomUUID()}`;

  constructor(image: string) {
    this.#docker(["run", "--detach", "--rm", "--name", this.#name, image, "sleep", "600"]);
    this.#docker(["exec", this.#name, "sh", "-c", PREPARE]);
  }

  [Symbol.dispose](): void {
    Bun.spawnSync(["docker", "rm", "--force", this.#name]);
  }

  shell(script: string): string {
    return this.#docker([...this.#session([]), "bash", "-i", "-c", script]);
  }

  terminal(script: string): Terminal {
    return new Terminal(
      [
        "docker",
        ...this.#session(["--tty", "--env", "TERM=xterm-256color"]),
        "bash",
        "-i",
        "-c",
        script,
      ],
      { cwd: process.cwd(), env: { ...process.env, TERM: "xterm-256color" } },
    );
  }

  #session(options: string[]): string[] {
    const user = ["--user", "ana", "--env", "HOME=/home/ana", "--env", "SHELL=/bin/bash"];
    return [
      "exec",
      "--interactive",
      ...options,
      ...user,
      "--workdir",
      "/home/ana/proyecto",
      this.#name,
    ];
  }

  #docker(args: string[]): string {
    const run = Bun.spawnSync(["docker", ...args], { stdio: ["ignore", "pipe", "pipe"] });
    const text = run.stdout.toString() + run.stderr.toString();
    appendFileSync(evidence, `$ ${args.at(-1) ?? ""}\n${text}[código ${String(run.exitCode)}]\n\n`);
    if (!run.success) throw new Error(`${args.at(-1) ?? ""}: ${text}`);
    return text;
  }
}

async function finish(terminal: Terminal): Promise<string> {
  const { code, text } = await terminal.finish();
  appendFileSync(evidence, `${text}\n\n`);
  expect(code).toBe(0);
  return text;
}

test("un equipo limpio instala, usa, actualiza y desinstala el programa", async () => {
  using container = new Container("debian:stable-slim");
  expect(
    container.shell("! command -v gh && ! command -v bun && ! command -v cargo"),
  ).toBeDefined();
  expect(container.shell(INSTALL_COMMAND)).toContain(`dper-stack ${CURRENT} instalado`);
  expect(container.shell("command -v dper-stack")).toContain("/home/ana/.local/bin/dper-stack");
  expect(container.shell("dper-stack --version")).toContain(`dper-stack ${CURRENT}`);

  expect(container.shell("dper-stack list")).toContain("\nidea-to-spec\n");
  container.shell("dper-stack install --all");
  container.shell("test -s .claude/skills/idea-to-spec/SKILL.md");
  container.shell("test -s .agents/skills/idea-to-spec/SKILL.md");
  container.shell("echo mio > .claude/skills/idea-to-spec/SKILL.md");
  container.shell("dper-stack update --skills --yes");
  container.shell("! grep -qx mio .claude/skills/idea-to-spec/SKILL.md");
  expect(container.shell("dper-stack update")).toContain("No hay ninguna versión más nueva");
  container.shell("dper-stack remove --all --yes && test ! -e .claude/skills/idea-to-spec");

  using install = container.terminal("dper-stack");
  await install.waitFor("Enter elegir");
  await install.choose("Instalar todas");
  await install.acceptAllTools();
  await finish(install);
  container.shell("test -s .agents/skills/idea-to-spec/SKILL.md");

  container.shell("echo mio > .claude/skills/idea-to-spec/SKILL.md");
  using update = container.terminal("dper-stack");
  await update.waitFor("Actualizar skills (1)");
  await update.choose("Actualizar skills (1)");
  await update.waitFor("[x] idea-to-spec");
  update.send(KEYS.enter);
  await update.waitFor("¿Las actualizo?");
  await update.choose("Actualizar");
  await finish(update);
  container.shell("! grep -qx mio .claude/skills/idea-to-spec/SKILL.md");

  using remove = container.terminal("dper-stack");
  await remove.waitFor("Enter elegir");
  await remove.choose("Eliminar skills");
  await remove.waitFor("¿Qué skills quieres eliminar?");
  remove.send(KEYS.right);
  await remove.waitUntil(
    "todas marcadas",
    (screen) => screen.includes("[x]") && !screen.includes("[ ]"),
  );
  remove.send(KEYS.enter);
  await remove.waitFor("¿Las elimino?");
  await remove.choose("Eliminar");
  await finish(remove);
  container.shell("test ! -e .claude/skills/idea-to-spec");

  container.shell(INSTALL_COMMAND);
  container.shell('test "$(grep -c .local/bin: ~/.bashrc)" = 1');
  const program = "~/.local/bin/dper-stack";
  container.shell(`curl -fsSL -o ${program} ${RELEASES_URL}/download/v0.7.0/${PROGRAM_NAME}`);
  expect(container.shell("dper-stack --version")).toContain("dper-stack 0.7.0");
  expect(container.shell("dper-stack update")).toContain(`de la 0.7.0 a la ${CURRENT}`);
  expect(container.shell("dper-stack --version")).toContain(`dper-stack ${CURRENT}`);
  expect(container.shell("dper-stack list")).toContain("\nidea-to-spec\n");

  for (const command of UNINSTALL_COMMANDS) {
    if (command.startsWith("rm ") || command.endsWith("~/.bashrc")) container.shell(command);
  }
  container.shell("test ! -e ~/.local/bin/dper-stack && cmp ~/.bashrc /etc/skel/.bashrc");
});
