import { expect, test } from "bun:test";
import { mkdirSync, symlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import type { Answer } from "./support/github.ts";
import { Origin } from "./support/origin.ts";
import {
  AGENTS,
  CLAUDE,
  FOLDERS,
  SKILLS_URL,
  Sandbox,
  lock,
  readFiles,
  snapshot,
} from "./support/sandbox.ts";

const TOKEN = "ghp_tokenficticio1234567890";
const FAILED = "Error: no se pudieron descargar las skills de dper94/dper-stack";
const RETRY = "Revisa tu conexión y vuelve a intentarlo.\nDetalle: ";

const ORDERS = [
  ["list"],
  ["install", "--all"],
  ["update", "--skills", "--yes"],
  ["remove", "--all", "--yes"],
];

function serve(origin: Origin): Answer {
  return { kind: "response", status: 200, body: origin.tarball() };
}

test("cada fallo del repositorio se explica sin cambiar el proyecto", async () => {
  const complete = Origin.sample().tarball();
  const cases: [string, Answer, string][] = [
    ["404", { kind: "response", status: 404 }, `${FAILED}: GitHub respondió con el código 404.`],
    ["500", { kind: "response", status: 500 }, `${FAILED}: GitHub respondió con el código 500.`],
    [
      "conexión cortada",
      { kind: "disconnect" },
      `${FAILED}: no se pudo conectar con GitHub. ${RETRY}`,
    ],
    [
      "archivo cortado",
      { kind: "response", status: 200, body: complete.subarray(0, complete.length / 2) },
      `${FAILED}. ${RETRY}la descarga está incompleta o dañada`,
    ],
    [
      "sin skills",
      serve(new Origin().file("README.md", "vacío")),
      "Error: no hay ninguna skill en dper94/dper-stack.",
    ],
    [
      "enlace",
      serve(Origin.sample().link("alfa/enlace")),
      "que no se puede instalar: dper94-dper-stack-06f4617/alfa/enlace.",
    ],
    [
      "ruta hacia fuera",
      serve(Origin.sample().file("alfa/../../fuera.md", "peligro")),
      "que no se puede instalar: dper94-dper-stack-06f4617/alfa/../../fuera.md.",
    ],
  ];
  using sandbox = await Sandbox.create("T-03", Origin.sample());
  expect((await sandbox.run(["install", "--all"])).code).toBe(0);
  const before = sandbox.snapshot();
  for (const [name, answer, message] of cases) {
    sandbox.record(`## ${name}`);
    sandbox.setAnswer(SKILLS_URL, answer);
    for (const order of ORDERS) {
      const run = await sandbox.run(order, { environment: { GH_TOKEN: TOKEN } });
      expect(run.code).toBe(1);
      expect(run.stdout).toBe("");
      expect(run.stderr).toContain(message);
      expect(run.stderr).not.toContain(TOKEN);
      expect(sandbox.snapshot()).toEqual(before);
    }
  }
  for (const contents of readFiles(sandbox.root).values()) expect(contents).not.toContain(TOKEN);
});

test("sin red lo indica", async () => {
  using sandbox = await Sandbox.create("T-03", Origin.sample());
  sandbox.github.stop();
  const run = await sandbox.run(["install", "--all"]);
  expect(run.code).toBe(1);
  expect(run.stderr).toContain(`${FAILED}: no se pudo conectar con GitHub. ${RETRY}`);
  expect(sandbox.snapshot().size).toBe(0);
});

test("no atraviesa enlaces ni archivos en las carpetas de destino", async () => {
  for (const base of [".claude", ".agents"]) {
    for (const level of ["", "/skills", "/skills/alfa"]) {
      for (const isLink of [true, false]) {
        using sandbox = await Sandbox.create("T-03", Origin.sample());
        const outside = join(sandbox.root, "fuera");
        mkdirSync(outside);
        writeFileSync(join(outside, "importante.txt"), "no tocar");
        const path = sandbox.path(`${base}${level}`);
        mkdirSync(dirname(path), { recursive: true });
        if (isLink) symlinkSync(outside, path);
        else writeFileSync(path, "soy un archivo");
        const before = [sandbox.snapshot(), snapshot(outside)];

        const run = await sandbox.run(["install", "--all", "--yes"]);
        expect(run.code).toBe(1);
        expect(run.stderr).toContain(
          `Error: ${path} debe ser una carpeta normal, pero es un enlace o un archivo. No se ha cambiado nada.\n`,
        );
        expect([sandbox.snapshot(), snapshot(outside)]).toEqual(before);
      }
    }
  }
});

test("un fallo al copiar deja cada skill como estaba", async () => {
  const old = Origin.sample();
  const newer = old.file("alfa/SKILL.md", "# Alfa 2\n").file("nueva/SKILL.md", "# Nueva\n");
  const order = ["install", "--all", "--yes"];

  using partial = await Sandbox.create("T-03", old);
  expect((await partial.run(["install", "--all"])).code).toBe(0);
  partial.setOrigin(newer);
  {
    using _ = lock(partial.path(CLAUDE));
    const run = await partial.run(order);
    expect(run.code).toBe(1);
    expect(run.stdout.match(/permiso denegado/g)).toHaveLength(2);
    expect(run.stdout).toContain("  reemplazada   alfa\n");
    expect(run.stdout).toContain("  nueva         nueva\n");
    expect(run.stdout).toContain("  fallida       alfa: permiso denegado\n");
    expect(run.stderr).toEndWith(
      "\nLa instalación no se completó. Las skills con «fallida» o «no instalada» siguen como estaban.\n",
    );
  }
  for (const name of ["alfa", "nueva"]) partial.expectInstalled(AGENTS, name, newer);
  partial.expectInstalled(CLAUDE, "alfa", old);
  expect(partial.exists(`${CLAUDE}/nueva`)).toBe(false);
  partial.expectNoStaging();

  using untouched = await Sandbox.create("T-03", old);
  expect((await untouched.run(["install", "--all"])).code).toBe(0);
  untouched.setOrigin(newer);
  for (const base of [".claude", ".agents"]) {
    using _ = lock(untouched.path(base));
    const run = await untouched.run(order);
    expect(run.code).toBe(1);
    expect(run.stdout).toContain("permiso denegado");
    expect(run.stdout).toContain("no instalada");
    for (const folder of FOLDERS) {
      untouched.expectInstalled(folder, "alfa", old);
      expect(untouched.exists(`${folder}/nueva`)).toBe(false);
    }
    untouched.expectNoStaging();
  }
});
