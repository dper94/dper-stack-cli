import { expect } from "bun:test";
import {
  appendFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { startFakeGithub, type Answer, type FakeGithub } from "./github.ts";
import type { Origin } from "./origin.ts";

const REPOSITORY = resolve(import.meta.dir, "../..");

export const BINARY = join(REPOSITORY, "dist/dper-stack");

export const SKILLS_URL = "https://github.com/dper94/dper-stack/archive/HEAD.tar.gz";

export const CLAUDE = ".claude/skills";
export const AGENTS = ".agents/skills";
export const FOLDERS = [CLAUDE, AGENTS] as const;

export type RunOptions = { cwd?: string; environment?: Record<string, string> };

export type Run = { code: number | null; stdout: string; stderr: string };

export class Sandbox implements Disposable {
  readonly root: string;
  readonly project: string;
  readonly github: FakeGithub;
  readonly #evidence: string;
  readonly #answers: Map<string, Answer>;

  private constructor(
    root: string,
    evidence: string,
    github: FakeGithub,
    answers: Map<string, Answer>,
  ) {
    this.root = root;
    this.project = join(root, "project");
    this.github = github;
    this.#evidence = evidence;
    this.#answers = answers;
  }

  static async create(task: string, origin: Origin): Promise<Sandbox> {
    const root = mkdtempSync(join(tmpdir(), "dper-stack-test-"));
    for (const name of ["project", "home"]) mkdirSync(join(root, name));
    const run = process.env["E2E_RUN_ID"] ?? "local";
    const evidence = join(REPOSITORY, ".tmp/e2e-proof/005", run, task);
    mkdirSync(evidence, { recursive: true });
    const answers = new Map<string, Answer>();
    const github = await startFakeGithub(
      ({ url }) => answers.get(url) ?? { kind: "response", status: 404 },
    );
    const sandbox = new Sandbox(root, evidence, github, answers);
    sandbox.setOrigin(origin);
    return sandbox;
  }

  [Symbol.dispose](): void {
    this.github.stop();
    rmSync(this.root, { recursive: true, force: true });
  }

  setOrigin(origin: Origin): void {
    this.setAnswer(SKILLS_URL, { kind: "response", status: 200, body: origin.tarball() });
  }

  setAnswer(url: string, answer: Answer): void {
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
    return Bun.spawn([BINARY, ...args], {
      cwd,
      env: {
        PATH: "/usr/bin:/bin",
        HOME: join(this.root, "home"),
        ...this.github.environment,
        ...environment,
      },
      stdio: ["ignore", "pipe", "pipe"],
    });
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
