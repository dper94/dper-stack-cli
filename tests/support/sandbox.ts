import { expect } from "bun:test";
import {
  appendFileSync,
  chmodSync,
  copyFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createHash } from "node:crypto";
import { gzipSync } from "node:zlib";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { startFakeGithub, type Answer, type FakeGithub } from "./github.ts";
import manifest from "../../package.json" with { type: "json" };
import type { Origin } from "./origin.ts";
import { Terminal } from "./terminal.ts";

const REPOSITORY = resolve(import.meta.dir, "../..");

export const BINARY = join(REPOSITORY, "dist/dper-stack");

export const SKILLS_URL = "https://github.com/dper94/dper-stack/archive/HEAD.tar.gz";

export const CLAUDE = ".claude/skills";
export const AGENTS = ".agents/skills";
export const FOLDERS = [CLAUDE, AGENTS] as const;

export const RELEASES_URL = "https://github.com/dper94/dper-stack-cli/releases";
export const LATEST_URL = `${RELEASES_URL}/latest`;
export const PROGRAM_NAME = "dper-stack-x86_64-linux";
export const COMPRESSED_NAME = `${PROGRAM_NAME}.gz`;
export const CHECKSUM_NAME = `${PROGRAM_NAME}.sha256`;

export type Release = { tag: string; files: Map<string, Uint8Array> };

export function buildRelease(version: string, program: Uint8Array): Release {
  const sum = createHash("sha256").update(program).digest("hex");
  return {
    tag: `v${version}`,
    files: new Map<string, Uint8Array>([
      [COMPRESSED_NAME, gzipSync(program, { level: 1 })],
      [CHECKSUM_NAME, Buffer.from(`${sum}  ${PROGRAM_NAME}\n`)],
    ]),
  };
}

export function runnableRelease(version: string): Release {
  return buildRelease(version, Buffer.from(`#!/bin/sh\necho 'dper-stack ${version}'\n`));
}

export function evidenceFolder(task: string): string {
  const run = process.env["E2E_RUN_ID"] ?? "local";
  const folder = join(REPOSITORY, ".tmp/e2e-proof/005", run, task);
  mkdirSync(folder, { recursive: true });
  return folder;
}

export type RunOptions = { cwd?: string; environment?: Record<string, string> };

export type TerminalOptions = {
  environment?: Record<string, string>;
  stdoutFile?: string;
  rows?: number;
  cols?: number;
};

export type Run = { code: number | null; stdout: string; stderr: string };

export class Sandbox implements Disposable {
  readonly root: string;
  readonly project: string;
  readonly github: FakeGithub;
  program = BINARY;
  #usesRealNetwork = false;
  readonly #evidence: string;
  readonly #answers: Map<string, Answer | Promise<Answer>>;

  private constructor(
    root: string,
    evidence: string,
    github: FakeGithub,
    answers: Map<string, Answer | Promise<Answer>>,
  ) {
    this.root = root;
    this.project = join(root, "project");
    this.github = github;
    this.#evidence = evidence;
    this.#answers = answers;
  }

  static async create(task: string, origin: Origin): Promise<Sandbox> {
    const root = mkdtempSync(join(tmpdir(), "dper-stack-test-"));
    for (const name of ["project", "home", "bin"]) mkdirSync(join(root, name));
    const evidence = evidenceFolder(task);
    const answers = new Map<string, Answer | Promise<Answer>>();
    const github = await startFakeGithub(
      ({ url }) => answers.get(url) ?? { kind: "response", status: 404 },
    );
    const sandbox = new Sandbox(root, evidence, github, answers);
    sandbox.setOrigin(origin);
    sandbox.setRelease(runnableRelease(manifest.version));
    return sandbox;
  }

  [Symbol.dispose](): void {
    this.github.stop();
    rmSync(this.root, { recursive: true, force: true });
  }

  useRealNetwork(): void {
    this.#usesRealNetwork = true;
  }

  setOrigin(origin: Origin): void {
    this.setTarball(origin.tarball());
  }

  setTarball(body: Uint8Array): void {
    this.setAnswer(SKILLS_URL, { kind: "response", status: 200, body });
  }

  setRelease({ tag, files }: Release): void {
    for (const url of this.#answers.keys()) {
      if (url.startsWith(RELEASES_URL)) this.#answers.delete(url);
    }
    const location = `${RELEASES_URL}/tag/${tag}`;
    this.setAnswer(LATEST_URL, { kind: "response", status: 302, location });
    for (const [name, body] of files) {
      this.setAnswer(`${RELEASES_URL}/download/${tag}/${name}`, {
        kind: "response",
        status: 200,
        body,
      });
    }
  }

  installCopy(): string {
    const program = join(this.root, "programs/dper-stack");
    mkdirSync(dirname(program), { recursive: true });
    copyFileSync(BINARY, program);
    this.program = program;
    return program;
  }

  setAnswer(url: string, answer: Answer | Promise<Answer>): void {
    this.#answers.set(url, answer);
  }

  async run(args: readonly string[], options: RunOptions = {}): Promise<Run> {
    const child = this.spawn(args, options);
    const [stdout, stderr] = await Promise.all([child.stdout.text(), child.stderr.text()]);
    await child.exited;
    const run = { code: child.exitCode, stdout, stderr };
    this.record(
      `$ dper-stack ${args.join(" ")}\n[salida]\n${stdout}[errores]\n${stderr}[código ${String(run.code)}]\n`,
    );
    return run;
  }

  spawn(
    args: readonly string[],
    { cwd = this.project, environment = {} }: RunOptions = {},
  ): Bun.Subprocess<"ignore", "pipe", "pipe"> {
    return Bun.spawn([this.program, ...args], {
      cwd,
      env: { ...this.#environment(), ...environment },
      stdio: ["ignore", "pipe", "pipe"],
    });
  }

  terminal(args: readonly string[], options: TerminalOptions = {}): Terminal {
    const { environment = {}, stdoutFile, ...size } = options;
    const program = [this.program, ...args];
    const command =
      stdoutFile === undefined
        ? program
        : ["/bin/sh", "-c", 'out=$1; shift; exec "$@" > "$out"', "sh", stdoutFile, ...program];
    return new Terminal(command, {
      cwd: this.project,
      env: { ...this.#environment(), TERM: "xterm-256color", ...environment },
      ...size,
    });
  }

  #environment(): Record<string, string> {
    return {
      PATH: "/usr/bin:/bin",
      HOME: join(this.root, "home"),
      ...(this.#usesRealNetwork ? {} : this.github.environment),
    };
  }

  addCommand(name: string, script: string): void {
    writeFileSync(join(this.root, "bin", name), script, { mode: 0o755 });
  }

  path(relative: string): string {
    return join(this.project, relative);
  }

  names(folder: string): string[] {
    const path = this.path(folder);
    return existsSync(path) ? readdirSync(path).sort() : [];
  }

  exists(path: string): boolean {
    return lstatSync(this.path(path), { throwIfNoEntry: false }) !== undefined;
  }

  expectInstalled(folder: string, name: string, origin: Origin): void {
    expect(readFiles(join(this.path(folder), name))).toEqual(origin.skill(name));
  }

  expectNoStaging(): void {
    for (const base of [".claude", ".agents"]) {
      expect(this.names(base).filter((name) => name.startsWith(".dper-stack-"))).toEqual([]);
    }
  }

  record(text: string): void {
    appendFileSync(join(this.#evidence, "transcripcion.txt"), `${text}\n`);
  }

  write(path: string, contents: string): void {
    const target = this.path(path);
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, contents);
  }

  snapshot(): Map<string, string> {
    return snapshot(this.project);
  }
}

export function lock(folder: string): Disposable {
  chmodSync(folder, 0o555);
  return {
    [Symbol.dispose]: () => {
      chmodSync(folder, 0o755);
    },
  };
}

export function snapshot(folder: string): Map<string, string> {
  const paths = readdirSync(folder, { recursive: true, encoding: "utf8" }).sort();
  return new Map(
    paths.map((name) => {
      const path = join(folder, name);
      const data = lstatSync(path);
      const contents = data.isFile() ? readFileSync(path, "base64") : "";
      return [name, [data.mode, data.ino, data.mtimeMs, contents].join(" ")];
    }),
  );
}

export function readFiles(folder: string): Map<string, string> {
  const entries = readdirSync(folder, { recursive: true, withFileTypes: true });
  return new Map(
    entries
      .filter((entry) => entry.isFile())
      .map((entry) => {
        const path = join(entry.parentPath, entry.name);
        return [relative(folder, path), readFileSync(path, "utf8")];
      }),
  );
}
