import {
  appendFileSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { startFakeGithub, type Answer, type FakeGithub } from "./github.ts";
import type { Origin } from "./origin.ts";

const REPOSITORY = resolve(import.meta.dir, "../..");

export const BINARY = join(REPOSITORY, "dist/dper-stack");

export const SKILLS_URL = "https://github.com/dper94/dper-stack/archive/HEAD.tar.gz";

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

  async run(args: readonly string[]): Promise<Run> {
    const child = Bun.spawn([BINARY, ...args], {
      cwd: this.project,
      env: { PATH: "/usr/bin:/bin", HOME: join(this.root, "home"), ...this.github.environment },
      stdio: ["ignore", "pipe", "pipe"],
    });
    const [stdout, stderr] = await Promise.all([child.stdout.text(), child.stderr.text()]);
    await child.exited;
    const code = child.exitCode;
    this.record(
      `$ dper-stack ${args.join(" ")}\n[salida]\n${stdout}[errores]\n${stderr}[código ${String(code)}]\n`,
    );
    return { code, stdout, stderr };
  }

  record(text: string): void {
    appendFileSync(join(this.#evidence, "transcripcion.txt"), `${text}\n`);
  }

  write(path: string, contents: string): void {
    const target = join(this.project, path);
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
    paths.map((relative) => {
      const path = join(folder, relative);
      const data = lstatSync(path);
      const contents = data.isFile() ? readFileSync(path, "base64") : "";
      return [relative, [data.mode, data.ino, data.mtimeMs, contents].join(" ")];
    }),
  );
}
