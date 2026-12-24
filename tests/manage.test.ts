import { expect, test } from "bun:test";
import { renameSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { Origin } from "./support/origin.ts";
import { AGENTS, CLAUDE, FOLDERS, Sandbox, lock, readFiles, snapshot } from "./support/sandbox.ts";

const FOREIGN = "# Una skill de otra persona\n";
const NOTHING = "Este proyecto no tiene ninguna skill de dper-stack. No se ha cambiado nada.\n";
const OLD = Origin.sample();
const NEWER = OLD.file("alfa/SKILL.md", "# Alfa 2\n")
  .file("media/extra.md", "Archivo nuevo\n")
  .file("nueva/SKILL.md", "# Nueva\n");

async function onlyForeign(): Promise<Sandbox> {
  const sandbox = await Sandbox.create("T-04", OLD);
  for (const folder of FOLDERS) sandbox.write(`${folder}/ajena/SKILL.md`, FOREIGN);
  return sandbox;
}

async function installed(): Promise<Sandbox> {
  const sandbox = await onlyForeign();
  expect((await sandbox.run(["install", "--all"])).code).toBe(0);
  return sandbox;
}

function expectForeignIntact(sandbox: Sandbox): void {
  for (const folder of FOLDERS) {
    expect(readFiles(sandbox.path(`${folder}/ajena`))).toEqual(new Map([["SKILL.md", FOREIGN]]));
  }
}

function count(text: string, word: string): number {
  return text.split(word).length - 1;
}

test("update --skills --yes actualiza lo distinto y añade lo nuevo", async () => {
  using sandbox = await installed();
  rmSync(sandbox.path(`${AGENTS}/media`), { recursive: true });
  sandbox.write(`${CLAUDE}/zeta/sobra.md`, "mi edición");
  sandbox.setOrigin(NEWER);
  const run = await sandbox.run(["update", "--skills", "--yes"]);
  expect(run.code).toBe(0);
  expect(count(run.stdout, "actualizada ")).toBe(4);
  expect(count(run.stdout, "nueva         nueva")).toBe(2);
  for (const folder of FOLDERS) {
    for (const name of ["alfa", "zeta", "nueva"]) sandbox.expectInstalled(folder, name, NEWER);
  }
  sandbox.expectInstalled(CLAUDE, "media", NEWER);
  expect(sandbox.names(CLAUDE)).toEqual(["ajena", "alfa", "media", "nueva", "zeta"]);
  expect(sandbox.names(AGENTS)).toEqual(["ajena", "alfa", "nueva", "zeta"]);
  expect(sandbox.names("")).toEqual([".agents", ".claude"]);
  for (const base of [".claude", ".agents"]) expect(sandbox.names(base)).toEqual(["skills"]);

  const before = sandbox.snapshot();
  for (const names of [[], ["alfa"]]) {
    const again = await sandbox.run(["update", "--skills", ...names]);
    expect(again.code).toBe(0);
    expect(again.stdout).toEndWith("Las skills ya están al día. No se ha cambiado nada.\n");
  }
  expect(sandbox.snapshot()).toEqual(before);
  expectForeignIntact(sandbox);
});

test("update --skills con nombres toca solo esas y las herramientas en uso", async () => {
  using sandbox = await installed();
  sandbox.setOrigin(NEWER);
  const run = await sandbox.run(["update", "--skills", "--yes", "alfa", "zeta"]);
  expect(run.code).toBe(0);
  expect(count(run.stdout, "actualizada ")).toBe(2);
  for (const folder of FOLDERS) {
    sandbox.expectInstalled(folder, "alfa", NEWER);
    sandbox.expectInstalled(folder, "media", OLD);
  }

  using claudeOnly = await onlyForeign();
  expect((await claudeOnly.run(["install", "alfa", "--tools", "claude"])).code).toBe(0);
  expect((await claudeOnly.run(["update", "--skills", "--yes", "media"])).code).toBe(0);
  expect(claudeOnly.names(CLAUDE)).toEqual(["ajena", "alfa", "media"]);
  expect(claudeOnly.names(AGENTS)).toEqual(["ajena"]);
});

test("sin skills de dper-stack no hay nada que actualizar ni eliminar", async () => {
  for (const create of [onlyForeign, () => Sandbox.create("T-04", OLD)]) {
    using sandbox = await create();
    const before = sandbox.snapshot();
    for (const args of [
      ["update", "--skills"],
      ["remove", "--all"],
    ]) {
      const run = await sandbox.run(args);
      expect(run.code).toBe(0);
      expect(run.stdout).toBe(`Proyecto: ${sandbox.project}\n${NOTHING}`);
    }
    expect(sandbox.snapshot()).toEqual(before);
  }
});

test("remove elimina las skills indicadas o todas, y nada más", async () => {
  using some = await installed();
  rmSync(some.path(`${CLAUDE}/media`), { recursive: true });
  const partial = await some.run(["remove", "--yes", "media", "zeta"]);
  expect(partial.code).toBe(0);
  expect(count(partial.stdout, "eliminada ")).toBe(3);
  for (const folder of FOLDERS) {
    expect(some.names(folder)).toEqual(["ajena", "alfa"]);
    some.expectInstalled(folder, "alfa", OLD);
  }

  using all = await installed();
  all.write(`${CLAUDE}/alfa/SKILL.md`, "mi edición");
  const run = await all.run(["remove", "--all", "--yes"]);
  expect(run.code).toBe(0);
  expect(count(run.stdout, "eliminada ")).toBe(6);
  expect(run.stdout).toEndWith("\nListo.\n");
  for (const base of [".claude", ".agents"]) expect(all.names(base)).toEqual(["skills"]);
  for (const folder of FOLDERS) expect(all.names(folder)).toEqual(["ajena"]);
  expectForeignIntact(all);

  using clean = await Sandbox.create("T-04", OLD);
  expect((await clean.run(["install", "--all"])).code).toBe(0);
  expect((await clean.run(["remove", "--all", "--yes"])).code).toBe(0);
  for (const folder of FOLDERS) {
    expect(clean.exists(folder)).toBe(true);
    expect(clean.names(folder)).toEqual([]);
  }
});

test("rechaza las órdenes no válidas sin cambiar el proyecto", async () => {
  using sandbox = await installed();
  sandbox.write(`${CLAUDE}/zeta/SKILL.md`, "mi edición");
  sandbox.setOrigin(NEWER);
  const before = sandbox.snapshot();
  const needsYes = "Error: no se ha cambiado nada. Usa --yes para continuar sin preguntar.\n";
  const missing = (name: string): string =>
    `Error: estas skills no son de dper-stack o no están en el proyecto: ${name}.\nPuedes elegir: alfa, media, `;
  const cases: [string[], string][] = [
    [
      ["update", "--skills", "alfa", "nueva"],
      "Se actualizarán estas skills. Se perderán los cambios que hayas hecho en ellas:\n" +
        "  .claude/skills/alfa\n  .claude/skills/nueva (nueva)\n" +
        `  .agents/skills/alfa\n  .agents/skills/nueva (nueva)\n${needsYes}`,
    ],
    [
      ["remove", "zeta"],
      "Se eliminarán estas skills del proyecto:\n" +
        "  .claude/skills/zeta (distinta: puede tener cambios tuyos)\n" +
        `  .agents/skills/zeta\n${needsYes}`,
    ],
    [["update", "--skills", "--yes", "alfa", "no-existe"], missing("no-existe")],
    [["update", "--skills", "--yes", "alfa", "ajena"], missing("ajena")],
    [["remove", "--yes", "alfa", "no-existe"], missing("no-existe")],
    [["remove", "--yes", "alfa", "ajena"], missing("ajena")],
    [["remove", "--yes", "alfa", "nueva"], `${missing("nueva")}zeta.`],
    [["remove"], "usa --all para elegirlas todas.\n\nUso:"],
    [["remove", "--all", "alfa"], "pero no ambos a la vez.\n\nUso:"],
    [["update", "alfa"], "Error: falta --skills para actualizar las skills."],
    [["update", "--yes"], "Error: falta --skills para actualizar las skills."],
    [["remove", "--tools", "claude"], "Error: la opción «--tools» no existe."],
  ];
  for (const [args, message] of cases) {
    const run = await sandbox.run(args);
    expect(run.code).toBe(1);
    expect(run.stderr).toContain(message);
    expect(sandbox.snapshot()).toEqual(before);
  }
});

test("no sigue enlaces, pero opera con las demás skills", async () => {
  const orders = [
    ["update", "--skills", "--yes"],
    ["remove", "--all", "--yes"],
  ];
  for (const path of [".claude", AGENTS, `${CLAUDE}/alfa`]) {
    for (const isLink of [true, false]) {
      using sandbox = await installed();
      const full = sandbox.path(path);
      const outside = join(sandbox.root, "fuera");
      renameSync(full, outside);
      if (isLink) symlinkSync(outside, full);
      else writeFileSync(full, "soy un archivo");
      sandbox.setOrigin(NEWER);
      const outsideBefore = snapshot(outside);
      const before = sandbox.snapshot();
      for (const args of orders) {
        const run = await sandbox.run(args);
        expect(run.code).toBe(1);
        expect(run.stderr).toContain(`Error: ${full} debe ser una carpeta normal`);
        expect(sandbox.snapshot()).toEqual(before);
      }
      if (path.endsWith("alfa")) {
        for (const args of [
          ["update", "--skills", "--yes", "media"],
          ["remove", "--yes", "media"],
        ]) {
          expect((await sandbox.run(args)).code).toBe(0);
        }
        expect(sandbox.exists(path)).toBe(true);
      }
      expect(snapshot(outside)).toEqual(outsideBefore);
    }
  }
});

test("un fallo parcial informa de cada skill", async () => {
  for (const [args, done, perFolder] of [
    [["update", "--skills", "--yes"], "actualizada ", 3],
    [["remove", "--yes", "alfa", "media"], "eliminada ", 2],
  ] as const) {
    using sandbox = await installed();
    sandbox.setOrigin(NEWER);
    const skills = (): unknown => FOLDERS.map((folder) => snapshot(sandbox.path(folder)));
    const before = skills();
    {
      using _ = lock(sandbox.path(".agents"));
      const run = await sandbox.run(args);
      expect(run.code).toBe(1);
      expect(run.stdout).toContain("permiso denegado");
      expect(count(run.stdout, "pendiente ")).toBe(perFolder * 2 - 1);
    }
    expect(skills()).toEqual(before);
    sandbox.expectNoStaging();
    {
      using _ = lock(sandbox.path(CLAUDE));
      const run = await sandbox.run(args);
      expect(run.code).toBe(1);
      expect(count(run.stdout, done)).toBe(2);
      expect(count(run.stdout, "permiso denegado")).toBe(perFolder);
      expect(run.stderr).toContain("no se completó");
    }
    for (const name of ["alfa", "media"]) {
      sandbox.expectInstalled(CLAUDE, name, OLD);
      if (args[0] === "update") sandbox.expectInstalled(AGENTS, name, NEWER);
      else expect(sandbox.exists(`${AGENTS}/${name}`)).toBe(false);
    }
    sandbox.expectNoStaging();
    expectForeignIntact(sandbox);
  }
});
