import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { gunzipSync } from "node:zlib";
import manifest from "../package.json" with { type: "json" };

const REPOSITORY = "dper94/dper-stack-cli";
const BINARY = "dper-stack-x86_64-linux";
const BUN_VERSION = "1.5";
const MAX_COMPRESSED_BYTES = 30_000_000;
const MAX_GLIBC_MINOR = 17;
const GLIBC_LIBRARIES = new Set([
  "ld-linux-x86-64.so.2",
  "libc.so.6",
  "libdl.so.2",
  "libm.so.6",
  "libpthread.so.0",
  "librt.so.1",
]);

const root = resolve(import.meta.dir, "..");
const { version } = manifest;
const tag = `v${version}`;

class Rejected extends Error {}

const folder = mkdtempSync(join(tmpdir(), "dper-stack-release-"));
try {
  const commit = checkRepository();
  buildAndTest();
  const files = prepareFiles();
  publish(commit, files);
} catch (error) {
  if (!(error instanceof Rejected)) throw error;
  console.error(`Error: ${error.message}\nNo se ha publicado nada.`);
  process.exitCode = 1;
} finally {
  rmSync(folder, { recursive: true, force: true });
}

function checkRepository(): string {
  require(Bun.version.startsWith(
    `${BUN_VERSION}.`,
  ), `hace falta Bun ${BUN_VERSION} para publicar, y esta es la versión ${Bun.version}.`);
  require(/^\d+\.\d+\.\d+$/.test(version), `la versión «${version}» no es MAYOR.MENOR.PARCHE.`);
  const changes = read(["git", "status", "--porcelain"], "no se pudo consultar git.");
  require(changes === "", "hay cambios sin guardar en git.");
  const unreachable = "no se pudo consultar main en GitHub.";
  read(["git", "fetch", "--quiet", "origin", "main"], unreachable);
  const commit = read(["git", "rev-parse", "HEAD"], "no se pudo consultar git.");
  require(commit ===
    read(
      ["git", "rev-parse", "FETCH_HEAD"],
      unreachable,
    ), "tu copia no coincide con main en GitHub. Ejecuta «git switch main && git pull».");
  const existing = read(
    ["git", "ls-remote", "--tags", "origin", `refs/tags/${tag}`],
    "no se pudieron consultar las versiones publicadas.",
  );
  require(existing ===
    "", `la versión ${tag} ya existe en GitHub. Cambia la versión en package.json.`);
  return commit;
}

function buildAndTest(): void {
  const bun = process.execPath;
  console.log("Comprobando el código...");
  require(show([bun, "check"]), "la comprobación de tipos ha fallado.");
  require(show([bun, "lint", "--max-warnings", "0"]), "el análisis del código ha fallado.");
  console.log(`Compilando dper-stack ${version}...`);
  require(show([bun, "scripts/build.ts"]), "la compilación ha fallado.");
  console.log("Ejecutando los tests...");
  require(show([bun, "scripts/test.ts", "--built"]), "los tests han fallado.");
}

function prepareFiles(): string[] {
  const binary = join(folder, BINARY);
  copyFileSync(join(root, "dist/dper-stack"), binary);
  const answer = read([binary, "--version"], "el binario no arranca.");
  require(answer ===
    `dper-stack ${version}`, `el binario responde «${answer}», no la versión ${version}.`);
  checkLibraries(binary);

  const contents = readFileSync(binary);
  const compressed = compress(binary);
  require(reproduces(compressed, contents), "el archivo comprimido no reproduce el binario.");
  const size = (compressed.length / 1_000_000).toFixed(1);
  require(compressed.length <=
    MAX_COMPRESSED_BYTES, `el archivo comprimido ocupa ${size} MB, más de los 30 MB permitidos.`);
  console.log(`El archivo comprimido ocupa ${size} MB.`);

  const sum = createHash("sha256").update(contents).digest("hex");
  writeFileSync(`${binary}.gz`, compressed);
  writeFileSync(`${binary}.sha256`, `${sum}  ${BINARY}\n`);
  return [binary, `${binary}.sha256`, `${binary}.gz`];
}

function checkLibraries(binary: string): void {
  const failure = "no se pudo examinar el binario.";
  const dynamic = read(["readelf", "--dynamic", "--version-info", "--wide", binary], failure);
  const libraries = [...dynamic.matchAll(/\(NEEDED\).*\[(.+)\]/g)].map(([, name = ""]) => name);
  const foreign = libraries.filter((name) => !GLIBC_LIBRARIES.has(name));
  require(foreign.length ===
    0, `el binario requiere librerías que no son de glibc: ${foreign.join(", ")}.`);
  const minors = [...dynamic.matchAll(/\bGLIBC_2\.(\d+)/g)].map(([, minor]) => Number(minor));
  const newest = Math.max(0, ...minors);
  require(newest <= MAX_GLIBC_MINOR, `el binario requiere glibc 2.${String(newest)}.`);
}

function compress(binary: string): Buffer {
  const run = Bun.spawnSync(["gzip", "-9", "--no-name", "--stdout", binary], {
    stdio: ["ignore", "pipe", "inherit"],
  });
  require(run.success, "no se pudo comprimir el binario.");
  return run.stdout;
}

function reproduces(compressed: Buffer, contents: Buffer): boolean {
  try {
    return gunzipSync(compressed, { maxOutputLength: contents.length + 1 }).equals(contents);
  } catch {
    return false;
  }
}

function publish(commit: string, files: string[]): void {
  console.log(`Publicando ${tag}...`);
  const settings = ["--repo", REPOSITORY, "--target", commit, "--title", tag, "--generate-notes"];
  if (show(["gh", "release", "create", tag, ...files, ...settings])) return;
  console.error(
    `Error: gh no completó la publicación. Revisa https://github.com/${REPOSITORY}/releases antes de reintentar.`,
  );
  process.exitCode = 1;
}

function require(condition: boolean, reason: string): asserts condition {
  if (!condition) throw new Rejected(reason);
}

function show(command: string[]): boolean {
  return Bun.spawnSync(command, { cwd: root, stdio: ["ignore", "inherit", "inherit"] }).success;
}

function read(command: string[], failure: string): string {
  const run = Bun.spawnSync(command, { cwd: root, stdio: ["ignore", "pipe", "inherit"] });
  require(run.success, failure);
  return run.stdout.toString().trim();
}
