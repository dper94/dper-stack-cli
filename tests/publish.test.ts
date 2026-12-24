import { expect, test } from "bun:test";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { gunzipSync } from "node:zlib";
import { CHECKSUM_NAME, COMPRESSED_NAME, PROGRAM_NAME, evidenceFolder } from "./support/sandbox.ts";

const REPOSITORY = resolve(import.meta.dir, "..");
const COPIED = [
  "scripts/build.ts",
  "scripts/test.ts",
  "scripts/publish.ts",
  "tsconfig.json",
  "bunfig.toml",
];
const MAIN = `import manifest from "../package.json" with { type: "json" };

console.log(\`dper-stack \${manifest.version}\`);
`;
const PASSING = `import { expect, test } from "bun:test";

test("responde", () => {
  expect(Bun.spawnSync(["dist/dper-stack", "--version"]).success).toBe(true);
});
`;

class Project implements Disposable {
  readonly root = mkdtempSync(join(tmpdir(), "dper-stack-publish-"));
  readonly folder = join(this.root, "cli");
  readonly published = join(this.root, "publicado");
  readonly #evidence = join(evidenceFolder("T-17"), "transcripcion.txt");

  constructor() {
    for (const name of ["bin", "publicado", "cli", "tmp"]) mkdirSync(join(this.root, name));
    this.#run(this.root, ["git", "init", "--quiet", "--bare", "-b", "main", "remoto"]);
    this.git("init", "--quiet", "-b", "main");
    this.git("remote", "add", "origin", "../remoto");
    this.git("config", "user.name", "Prueba");
    this.git("config", "user.email", "prueba@example.com");
    for (const path of COPIED) {
      mkdirSync(dirname(join(this.folder, path)), { recursive: true });
      copyFileSync(join(REPOSITORY, path), join(this.folder, path));
    }
    symlinkSync(join(REPOSITORY, "node_modules"), join(this.folder, "node_modules"));
    this.write(".gitignore", "node_modules\ndist/\n");
    this.setVersion("1.2.3");
    this.write("src/main.ts", MAIN);
    this.write("tests/prueba.test.ts", PASSING);
    this.addCommand(
      "gh",
      `for file; do [ -f "$file" ] && cp "$file" '${this.published}/'; done\nprintf '%s\\n' "$*" > '${this.published}/orden'`,
    );
    this.push();
  }

  [Symbol.dispose](): void {
    rmSync(this.root, { recursive: true, force: true });
  }

  setVersion(version: string): void {
    const scripts = { release: "bun scripts/publish.ts" };
    this.write("package.json", JSON.stringify({ name: "dper-stack", version, scripts }));
  }

  write(path: string, contents: string): void {
    const target = join(this.folder, path);
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, contents);
  }

  addCommand(name: string, script: string): void {
    const path = join(this.root, "bin", name);
    writeFileSync(path, `#!/bin/sh\n${script}\n`);
    chmodSync(path, 0o755);
  }

  git(...args: string[]): string {
    return this.#run(this.folder, ["git", ...args]);
  }

  commit(): void {
    this.git("add", "--all");
    this.git("commit", "--quiet", "--no-gpg-sign", "--allow-empty", "-m", "Cambio");
  }

  push(): void {
    this.commit();
    this.git("push", "--quiet", "origin", "main");
  }

  publish(command = ["run", "release"]): { code: number | null; text: string } {
    const run = Bun.spawnSync([process.execPath, ...command], {
      cwd: this.folder,
      env: {
        PATH: `${join(this.root, "bin")}:${dirname(process.execPath)}:/usr/bin:/bin`,
        HOME: this.root,
        TMPDIR: join(this.root, "tmp"),
      },
      stdio: ["ignore", "pipe", "pipe"],
    });
    const text = run.stdout.toString() + run.stderr.toString();
    writeFileSync(this.#evidence, `${text}[código ${String(run.exitCode)}]\n\n`, { flag: "a" });
    return { code: run.exitCode, text };
  }

  expectRejected(reason: string, command?: string[]): void {
    const { code, text } = this.publish(command);
    expect(text).toContain(reason);
    expect(text).toContain("No se ha publicado nada.");
    expect(code).toBe(1);
    expect(readdirSync(this.published)).toEqual([]);
    expect(readdirSync(join(this.root, "tmp"))).toEqual([]);
  }

  #run(cwd: string, command: string[]): string {
    const run = Bun.spawnSync(command, { cwd });
    if (!run.success) throw new Error(`${command.join(" ")}: ${run.stderr.toString()}`);
    return run.stdout.toString().trim();
  }
}

test("rechaza publicar desde un repositorio que no está listo", () => {
  using project = new Project();
  project.expectRejected("hace falta Bun 1.5 para publicar, y esta es la versión 1.6.0", [
    "--define",
    'Bun.version="1.6.0"',
    "scripts/publish.ts",
  ]);

  project.write("nuevo.txt", "sin guardar\n");
  project.expectRejected("hay cambios sin guardar");
  project.commit();
  project.expectRejected("no coincide con main");
  project.git("push", "--quiet", "origin", "main");

  project.git("push", "--quiet", "origin", "main:refs/tags/v1.2.3");
  project.expectRejected("la versión v1.2.3 ya existe");
  project.git("push", "--quiet", "origin", ":refs/tags/v1.2.3");

  project.setVersion("1.2");
  project.push();
  project.expectRejected("la versión «1.2» no es MAYOR.MENOR.PARCHE");
  expect(existsSync(join(project.folder, "dist"))).toBe(false);
});

test("rechaza un código que no supera las comprobaciones", () => {
  using project = new Project();
  for (const [path, contents, reason] of [
    ["src/main.ts", `${MAIN}const count: number = "uno";\nconsole.log(count);\n`, "de tipos ha"],
    ["src/main.ts", `${MAIN}const value: any = 1;\nconsole.log(value);\n`, "del código ha fallado"],
    ["src/main.ts", `${MAIN.replace("console.log(", "console.log(1, ")}`, "no la versión 1.2.3"],
    ["scripts/build.ts", "process.exitCode = 1;\n", "la compilación ha fallado"],
    ["tests/prueba.test.ts", PASSING.replace("true", "false"), "los tests han fallado"],
  ] as const) {
    const original = readFileSync(join(project.folder, path), "utf8");
    project.write(path, contents);
    project.push();
    project.expectRejected(reason);
    project.write(path, original);
  }
  project.push();
  for (const script of ["echo 'no es gzip'", "printf 'otro' | /usr/bin/gzip -c"]) {
    project.addCommand("gzip", script);
    project.expectRejected("el archivo comprimido no reproduce el binario");
  }
});

test("publica el binario, la suma y el archivo comprimido", () => {
  using project = new Project();
  const { code, text } = project.publish();
  expect(text).toContain("Publicando v1.2.3");
  expect(code).toBe(0);
  expect(readdirSync(project.published).sort()).toEqual(
    [PROGRAM_NAME, COMPRESSED_NAME, CHECKSUM_NAME, "orden"].sort(),
  );
  const order = readFileSync(join(project.published, "orden"), "utf8");
  expect(order).toStartWith("release create v1.2.3 ");
  expect(order).toContain(
    `--repo dper94/dper-stack-cli --target ${project.git("rev-parse", "HEAD")} --title v1.2.3`,
  );

  const binary = join(project.published, PROGRAM_NAME);
  const contents = readFileSync(binary);
  expect(contents.equals(readFileSync(join(project.folder, "dist/dper-stack")))).toBe(true);
  const sum = createHash("sha256").update(contents).digest("hex");
  expect(readFileSync(join(project.published, CHECKSUM_NAME), "utf8")).toBe(
    `${sum}  ${PROGRAM_NAME}\n`,
  );
  const compressed = join(project.published, COMPRESSED_NAME);
  expect(gunzipSync(readFileSync(compressed)).equals(contents)).toBe(true);
  expect(statSync(compressed).size).toBeLessThanOrEqual(30_000_000);
  chmodSync(binary, 0o755);
  expect(Bun.spawnSync([binary, "--version"]).stdout.toString()).toBe("dper-stack 1.2.3\n");

  project.addCommand("gh", "exit 1");
  const failed = project.publish();
  expect(failed.code).toBe(1);
  expect(failed.text).toContain("gh no completó la publicación");
  expect(failed.text).not.toContain("No se ha publicado nada");
});
