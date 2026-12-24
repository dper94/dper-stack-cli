import { expect, test } from "bun:test";
import {
  chmodSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  readlinkSync,
  statSync,
  symlinkSync,
} from "node:fs";
import { dirname, join } from "node:path";
import manifest from "../package.json" with { type: "json" };
import type { Answer } from "./support/github.ts";
import { Origin } from "./support/origin.ts";
import {
  CHECKSUM_NAME,
  COMPRESSED_NAME,
  LATEST_URL,
  RELEASES_URL,
  Sandbox,
  buildRelease,
  lock,
  runnableRelease,
  type Release,
} from "./support/sandbox.ts";

const INSTALLED = manifest.version;
const NEWER = runnableRelease("99.0.0");
const CHECKING = "Buscando la última versión de dper-stack...\n";
const DOWNLOADING = `${CHECKING}Descargando dper-stack 99.0.0...\n`;
const COMPRESSED_URL = `${RELEASES_URL}/download/v99.0.0/${COMPRESSED_NAME}`;
const CHECKSUM_URL = `${RELEASES_URL}/download/v99.0.0/${CHECKSUM_NAME}`;

async function create(): Promise<{ sandbox: Sandbox; program: string }> {
  const sandbox = await Sandbox.create("T-09", Origin.sample());
  return { sandbox, program: sandbox.installCopy() };
}

function state(program: string): unknown {
  const { mode, ino, mtimeMs } = statSync(program);
  return { mode, ino, mtimeMs, sum: Bun.hash(readFileSync(program)) };
}

function filesNextTo(program: string): number {
  return readdirSync(dirname(program)).length;
}

function changing(name: string, contents: Uint8Array | undefined): Release {
  const files = new Map(NEWER.files);
  if (contents === undefined) files.delete(name);
  else files.set(name, contents);
  return { ...NEWER, files };
}

test.each([
  ["99.0.0", false],
  ["0.10.0", false],
  ["99.0.0", true],
])("update pasa a la %s con el .gz (por un enlace: %p)", async (version, throughLink) => {
  const { sandbox, program } = await create();
  using _ = sandbox;
  chmodSync(program, 0o750);
  const link = join(sandbox.root, "bin/dper-stack");
  if (throughLink) {
    mkdirSync(dirname(link));
    symlinkSync(program, link);
    sandbox.program = link;
  }
  sandbox.setRelease(runnableRelease(version));
  const run = await sandbox.run(["update"]);
  expect(run).toEqual({
    code: 0,
    stdout: `dper-stack se ha actualizado de la ${INSTALLED} a la ${version}.\nVuelve a abrirlo para usar la versión nueva.\n`,
    stderr: `${CHECKING}Descargando dper-stack ${version}...\n`,
  });
  expect(sandbox.github.requests.map(({ url }) => url)).toEqual([
    LATEST_URL,
    `${RELEASES_URL}/download/v${version}/${CHECKSUM_NAME}`,
    `${RELEASES_URL}/download/v${version}/${COMPRESSED_NAME}`,
  ]);
  expect(statSync(program).mode & 0o777).toBe(0o750);
  expect(filesNextTo(program)).toBe(1);
  expect((await sandbox.run(["--version"])).stdout).toBe(`dper-stack ${version}\n`);
  if (throughLink) expect(readlinkSync(link)).toBe(program);
});

test("sin una versión más nueva no descarga nada", async () => {
  const { sandbox, program } = await create();
  using _ = sandbox;
  const before = state(program);
  for (const version of [INSTALLED, "0.0.9"]) {
    sandbox.setRelease(runnableRelease(version));
    expect(await sandbox.run(["update"])).toEqual({
      code: 0,
      stdout: `No hay ninguna versión más nueva que la tuya (${INSTALLED}).\n`,
      stderr: CHECKING,
    });
  }
  expect(state(program)).toEqual(before);
  expect(sandbox.github.requests.map(({ url }) => url)).toEqual([LATEST_URL, LATEST_URL]);
});

test("cada fallo se explica y conserva el programa", async () => {
  const { sandbox, program } = await create();
  using _ = sandbox;
  const before = state(program);
  const check = async (name: string, message: string): Promise<void> => {
    sandbox.record(`## ${name}`);
    const run = await sandbox.run(["update"]);
    expect(run.code).toBe(1);
    expect(run.stdout).toBe("");
    expect(run.stderr).toContain(`Error: ${message}`);
    expect(run.stderr).toEndWith(`\nSigues teniendo la versión ${INSTALLED}.\n`);
    expect(state(program)).toEqual(before);
    expect(filesNextTo(program)).toBe(1);
  };

  const compressed = NEWER.files.get(COMPRESSED_NAME) ?? new Uint8Array();
  const otherSum = runnableRelease("98.0.0").files.get(CHECKSUM_NAME);
  const releases: [string, Release, string][] = [
    ["otra suma", changing(CHECKSUM_NAME, otherSum), "la descarga no es válida"],
    ["suma vacía", changing(CHECKSUM_NAME, new Uint8Array()), "la descarga no es válida"],
    ["gz dañado", changing(COMPRESSED_NAME, Buffer.from("basura")), "la descarga no es válida"],
    [
      "gz cortado",
      changing(COMPRESSED_NAME, compressed.subarray(0, compressed.length / 2)),
      "la descarga no es válida",
    ],
    ["sin gz", changing(COMPRESSED_NAME, undefined), "la versión 99.0.0 está incompleta"],
    ["sin suma", changing(CHECKSUM_NAME, undefined), "la versión 99.0.0 está incompleta"],
    ...["nightly", "v1.2", "v1.2.3.4", "1.2.3"].map((tag): [string, Release, string] => [
      `etiqueta ${tag}`,
      { ...NEWER, tag },
      `no se reconoce la última versión de dper94/dper-stack-cli: «${tag}».`,
    ]),
  ];
  for (const [name, release, message] of releases) {
    sandbox.setRelease(release);
    await check(name, message);
  }

  const failed = "no se pudo obtener la última versión de dper94/dper-stack-cli: ";
  const answers: [string, string, Answer, string][] = [
    ...[403, 404, 500].map((status): [string, string, Answer, string] => [
      `código ${String(status)}`,
      LATEST_URL,
      { kind: "response", status },
      `${failed}GitHub respondió con el código ${String(status)}.`,
    ]),
    [
      "corte al consultar",
      LATEST_URL,
      { kind: "disconnect" },
      `${failed}no se pudo conectar con GitHub.`,
    ],
    [
      "corte al descargar",
      COMPRESSED_URL,
      { kind: "disconnect" },
      `${failed}no se pudo conectar con GitHub.`,
    ],
    [
      "sin versiones",
      LATEST_URL,
      { kind: "response", status: 302, location: RELEASES_URL },
      "todavía no hay ninguna versión publicada en dper94/dper-stack-cli.",
    ],
  ];
  for (const [name, url, answer, message] of answers) {
    sandbox.setRelease(NEWER);
    sandbox.setAnswer(url, answer);
    await check(name, message);
  }

  sandbox.setRelease(NEWER);
  using __ = lock(dirname(program));
  await check("sin permiso", `no se puede reemplazar ${program}: permiso denegado.`);
});

test("Ctrl+C durante la consulta o las descargas no cambia nada", async () => {
  for (const url of [LATEST_URL, CHECKSUM_URL, COMPRESSED_URL]) {
    const { sandbox, program } = await create();
    using _ = sandbox;
    const before = state(program);
    sandbox.setRelease(NEWER);
    sandbox.setAnswer(url, { kind: "hang" });
    const child = sandbox.spawn(["update"]);
    const stderr = child.stderr.text();
    while (!sandbox.github.requests.some((request) => request.url === url)) await Bun.sleep(1);
    child.kill("SIGINT");
    expect(await child.exited).toBe(0);
    expect(await stderr).toBe(
      `${url === LATEST_URL ? CHECKING : DOWNLOADING}Cancelado. No se ha cambiado nada.\n`,
    );
    expect(state(program)).toEqual(before);
    expect(filesNextTo(program)).toBe(1);
  }
});

test.each(["SIGINT", "SIGKILL"] as const)(
  "%s al reemplazar deja un programa completo",
  async (signal) => {
    const contents = Buffer.alloc(8 * 1024 * 1024, "#");
    contents.write("#!/bin/sh\necho 'dper-stack 99.0.0'\nexit 0\n");
    const release = buildRelease("99.0.0", contents);
    const history: string[] = [];
    for (const delay of [0, 0, 1, 2, 4, 8, 16, 40]) {
      const { sandbox, program } = await create();
      using _ = sandbox;
      sandbox.setRelease(release);
      const child = sandbox.spawn(["update"]);
      while (filesNextTo(program) === 1 && child.exitCode === null) await Bun.sleep(0);
      await Bun.sleep(delay);
      child.kill(signal);
      await child.exited;
      const { stdout } = await sandbox.run(["--version"]);
      expect(["dper-stack 99.0.0\n", `dper-stack ${INSTALLED}\n`]).toContain(stdout);
      if (signal === "SIGINT") {
        expect(child.exitCode).toBe(0);
        expect(filesNextTo(program)).toBe(1);
      }
      history.push(stdout.trim());
    }
    expect(history).toContain(`dper-stack ${INSTALLED}`);
  },
);
