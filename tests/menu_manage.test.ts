import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import manifest from "../package.json" with { type: "json" };
import BRAIN from "../assets/brain.txt" with { type: "text" };
import type { Answer } from "./support/github.ts";
import { Origin } from "./support/origin.ts";
import {
  CLAUDE,
  FOLDERS,
  LATEST_URL,
  RELEASES_URL,
  SKILLS_URL,
  Sandbox,
  readFiles,
  runnableRelease,
} from "./support/sandbox.ts";
import { KEYS, type Terminal } from "./support/terminal.ts";

const FOREIGN = "# Una skill de otra persona\n";
const OLD = Origin.sample();
const NEWER = OLD.file("alfa/SKILL.md", "# Alfa 2\n")
  .file("media/extra.md", "Archivo nuevo\n")
  .file("nueva/SKILL.md", "# Nueva\n");
const NOTICE = `Hay una versión nueva: 99.0.0 (tienes la ${manifest.version})`;
const INITIAL = ["Instalar todas", "Elegir skills", "Eliminar skills", "Salir"];

async function onlyForeign(): Promise<Sandbox> {
  const sandbox = await Sandbox.create("T-13", OLD);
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

async function openMenu(sandbox: Sandbox, environment = {}): Promise<Terminal> {
  const terminal = sandbox.terminal([], { environment });
  await terminal.waitFor("Enter elegir");
  return terminal;
}

function options(screen: string): string[] {
  const lines = screen.split("\n");
  const start = lines.findIndex((line) => line.includes("¿Qué quieres hacer?")) + 1;
  const end = lines.findIndex((line) => line.startsWith("["));
  return lines.slice(start, end).map((line) => line.slice(2).trim());
}

function hold(sandbox: Sandbox, url: string, answer: Answer): () => void {
  const { promise, resolve } = Promise.withResolvers<Answer>();
  sandbox.setAnswer(url, promise);
  return () => {
    resolve(answer);
  };
}

test.each([
  ["skills", {}],
  ["version", {}],
  ["skills", { NO_COLOR: "1" }],
  ["version", { NO_COLOR: "1" }],
])("las opciones aparecen sin mover la elegida (primero %s, %p)", async (first, environment) => {
  using sandbox = await installed();
  const before = sandbox.snapshot();
  sandbox.setRelease(runnableRelease("99.0.0"));
  const release = {
    skills: hold(sandbox, SKILLS_URL, {
      kind: "response",
      status: 200,
      body: NEWER.tarball(),
    }),
    version: hold(sandbox, LATEST_URL, {
      kind: "response",
      status: 302,
      location: `${RELEASES_URL}/tag/v99.0.0`,
    }),
  };
  using terminal = await openMenu(sandbox, environment);
  expect(performance.now() - terminal.started).toBeLessThan(500);
  expect(options(terminal.screen())).toEqual(INITIAL);
  terminal.send(KEYS.down);
  await terminal.waitFor("> Elegir skills");
  await terminal.waitFor("DPER STACK");

  const skillsFirst = first === "skills";
  const [update, updateSkills] = ["Actualizar a 99.0.0", "Actualizar skills (3)"];
  release[skillsFirst ? "skills" : "version"]();
  const middle = await terminal.waitFor(skillsFirst ? updateSkills : update);
  expect(options(middle)).toEqual([skillsFirst ? updateSkills : update, ...INITIAL]);
  expect(middle).toContain("> Elegir skills");
  release[skillsFirst ? "version" : "skills"]();
  const last = await terminal.waitFor(skillsFirst ? update : updateSkills);
  expect(options(last)).toEqual([update, updateSkills, ...INITIAL]);
  expect(last).toContain("> Elegir skills");
  expect(last).toContain(NOTICE);
  for (const line of BRAIN.trimEnd().split("\n")) expect(last).toContain(line.trimEnd());
  sandbox.record(last);
  terminal.send(KEYS.escape);
  expect((await terminal.finish()).code).toBe(0);
  expect(sandbox.snapshot()).toEqual(before);
});

test("sin novedades o sin red el menú no cambia", async () => {
  const check = async (sandbox: Sandbox, count: number, downloads: number): Promise<void> => {
    sandbox.github.requests.length = 0;
    using terminal = await openMenu(sandbox, { NO_COLOR: "1" });
    const before = terminal.screen();
    expect(options(before)).toHaveLength(count);
    await Bun.sleep(400);
    expect(terminal.screen()).toBe(before);
    expect(before).not.toContain("Error");
    const urls = sandbox.github.requests.map(({ url }) => url);
    expect(urls.filter((url) => url === SKILLS_URL)).toHaveLength(downloads);
    expect(urls).toContain(LATEST_URL);
    terminal.send(KEYS.escape);
    expect((await terminal.finish()).code).toBe(0);
  };
  using current = await installed();
  await check(current, 4, 1);
  current.setAnswer(SKILLS_URL, { kind: "disconnect" });
  current.setAnswer(LATEST_URL, { kind: "disconnect" });
  await check(current, 4, 1);
  current.setRelease(runnableRelease("0.0.9"));
  await check(current, 4, 1);
  using empty = await Sandbox.create("T-13", OLD);
  await check(empty, 3, 0);
});

test("se puede salir o instalar con las consultas pendientes", async () => {
  using sandbox = await installed();
  sandbox.setAnswer(SKILLS_URL, { kind: "hang" });
  sandbox.setAnswer(LATEST_URL, { kind: "hang" });
  using terminal = await openMenu(sandbox);
  await terminal.choose("Salir");
  const started = performance.now();
  expect((await terminal.finish()).code).toBe(0);
  expect(performance.now() - started).toBeLessThan(500);

  using pending = await Sandbox.create("T-13", OLD);
  pending.setAnswer(LATEST_URL, { kind: "hang" });
  using second = await openMenu(pending);
  await second.choose("Instalar todas");
  await second.acceptAllTools();
  expect((await second.finish()).code).toBe(0);
  expect(pending.names(CLAUDE)).toHaveLength(3);
});

async function openUpdateList(sandbox: Sandbox): Promise<Terminal> {
  sandbox.setOrigin(NEWER);
  const terminal = await openMenu(sandbox);
  await terminal.waitFor("Actualizar skills (3)");
  await terminal.choose("Actualizar skills (3)");
  const list = await terminal.waitUntil(
    "la lista",
    (screen) => screen.includes("¿Qué skills quieres actualizar?") && screen.includes("continuar]"),
  );
  for (const line of ["[x] alfa\n", "[x] media\n", "[x] nueva (nueva)\n"]) {
    expect(list).toContain(line);
  }
  expect(list).not.toContain("zeta");
  expect(list).not.toContain("ajena");
  return terminal;
}

async function waitQuestion(terminal: Terminal, question: string): Promise<string> {
  return await terminal.waitUntil(
    question,
    (screen) => screen.includes(question) && screen.includes("Enter elegir"),
  );
}

test("actualiza las skills marcadas", async () => {
  using sandbox = await installed();
  using terminal = await openUpdateList(sandbox);
  terminal.send(KEYS.left);
  await terminal.waitUntil("ninguna marcada", (screen) => !screen.includes("[x]"));
  terminal.send(KEYS.enter);
  await terminal.waitFor("Marca al menos una skill");
  await terminal.toggle("alfa");
  await terminal.toggle("nueva");
  terminal.send(KEYS.enter);
  const question = await waitQuestion(terminal, "¿Las actualizo?");
  expect(question).toContain("Se perderán los cambios");
  for (const folder of FOLDERS) {
    expect(question).toContain(`${folder}/alfa\n`);
    expect(question).toContain(`${folder}/nueva (nueva)`);
    expect(question).not.toContain(`${folder}/media`);
  }
  await terminal.choose("Actualizar");
  expect((await terminal.finish()).code).toBe(0);
  for (const folder of FOLDERS) {
    sandbox.expectInstalled(folder, "alfa", NEWER);
    sandbox.expectInstalled(folder, "nueva", NEWER);
    sandbox.expectInstalled(folder, "media", OLD);
  }
  expectForeignIntact(sandbox);

  using direct = await installed();
  direct.setOrigin(NEWER);
  using second = direct.terminal(["update", "--skills"]);
  await waitQuestion(second, "¿Las actualizo?");
  await second.choose("Actualizar");
  expect((await second.finish()).code).toBe(0);
  direct.expectInstalled(CLAUDE, "media", NEWER);
});

async function expectCancelled(
  sandbox: Sandbox,
  terminal: Terminal,
  before: Map<string, string>,
): Promise<void> {
  const { code, text } = await terminal.finish();
  expect(code).toBe(0);
  expect(text).toEndWith("Cancelado. No se ha cambiado nada.");
  expect(sandbox.snapshot()).toEqual(before);
}

test("cancelar la actualización no cambia nada", async () => {
  for (const [inList, key] of [
    [true, KEYS.escape],
    [true, KEYS.interrupt],
    [false, KEYS.escape],
    [false, KEYS.down + KEYS.enter],
  ] as const) {
    using sandbox = await installed();
    const before = sandbox.snapshot();
    using terminal = await openUpdateList(sandbox);
    if (!inList) {
      terminal.send(KEYS.enter);
      await waitQuestion(terminal, "¿Las actualizo?");
    }
    terminal.send(key);
    await expectCancelled(sandbox, terminal, before);
  }
});

async function openRemoveList(sandbox: Sandbox): Promise<Terminal> {
  const terminal = await openMenu(sandbox);
  await terminal.choose("Eliminar skills");
  const list = await terminal.waitUntil(
    "la lista",
    (screen) => screen.includes("¿Qué skills quieres eliminar?") && screen.includes("continuar]"),
  );
  for (const name of ["alfa", "media", "zeta"]) expect(list).toContain(`[ ] ${name}`);
  expect(list).not.toContain("[x]");
  expect(list).not.toContain("ajena");
  return terminal;
}

test("elimina las skills marcadas", async () => {
  using sandbox = await installed();
  sandbox.write(`${CLAUDE}/alfa/SKILL.md`, "mi edición");
  using terminal = await openRemoveList(sandbox);
  terminal.send(KEYS.enter);
  await terminal.waitFor("Marca al menos una skill");
  await terminal.toggle("alfa");
  await terminal.toggle("zeta");
  terminal.send(KEYS.enter);
  const question = await waitQuestion(terminal, "¿Las elimino?");
  expect(question).toContain("> Cancelar");
  expect(question).toContain(".claude/skills/alfa (distinta: puede tener cambios tuyos)\n");
  expect(question).toContain(".agents/skills/alfa\n");
  expect(question).toContain(".claude/skills/zeta\n");
  expect(question).not.toContain("skills/media");
  await terminal.choose("Eliminar");
  expect((await terminal.finish()).code).toBe(0);
  for (const folder of FOLDERS) expect(sandbox.names(folder)).toEqual(["ajena", "media"]);

  using all = await installed();
  using second = await openRemoveList(all);
  second.send(KEYS.right);
  await second.waitUntil("todas marcadas", (screen) => screen.split("[x]").length === 4);
  second.send(KEYS.enter);
  await waitQuestion(second, "¿Las elimino?");
  await second.choose("Eliminar");
  expect((await second.finish()).code).toBe(0);
  for (const folder of FOLDERS) expect(all.names(folder)).toEqual(["ajena"]);
  expectForeignIntact(all);

  using direct = await installed();
  using third = direct.terminal(["remove", "media"]);
  await waitQuestion(third, "¿Las elimino?");
  await third.choose("Eliminar");
  expect((await third.finish()).code).toBe(0);
  for (const folder of FOLDERS) expect(direct.names(folder)).toEqual(["ajena", "alfa", "zeta"]);
});

test("cancelar la eliminación no cambia nada", async () => {
  for (const [inList, key] of [
    [true, KEYS.escape],
    [false, KEYS.enter],
    [false, KEYS.escape],
    [false, KEYS.interrupt],
  ] as const) {
    using sandbox = await installed();
    const before = sandbox.snapshot();
    using terminal = await openRemoveList(sandbox);
    if (!inList) {
      await terminal.toggle("alfa");
      terminal.send(KEYS.enter);
      await waitQuestion(terminal, "¿Las elimino?");
    }
    terminal.send(key);
    await expectCancelled(sandbox, terminal, before);
  }

  using foreign = await onlyForeign();
  using terminal = await openMenu(foreign);
  await terminal.choose("Eliminar skills");
  const { code, text } = await terminal.finish();
  expect(code).toBe(0);
  expect(text).toContain("no tiene ninguna skill de dper-stack");
  expectForeignIntact(foreign);
});

test("actualiza el programa sin tocar el proyecto", async () => {
  using sandbox = await Sandbox.create("T-13", OLD);
  const program = sandbox.installCopy();
  sandbox.setRelease(runnableRelease("99.0.0"));
  using terminal = await openMenu(sandbox);
  await terminal.waitFor("Actualizar a 99.0.0");
  await terminal.choose("Actualizar a 99.0.0");
  const { code, text } = await terminal.finish();
  expect(code).toBe(0);
  expect(text).toContain(`de la ${manifest.version} a la 99.0.0`);
  expect(text).toContain("Vuelve a abrirlo");
  expect(readFileSync(program, "utf8")).toStartWith("#!/bin/sh\n");
  expect((await sandbox.run(["--version"])).stdout).toBe("dper-stack 99.0.0\n");
  expect(sandbox.snapshot().size).toBe(0);
});

test("ofrece las instrucciones que faltan como actualización", async () => {
  const template = "## Descripción del proyecto\n\n[DESCRIPCIÓN]\n\n## 1. Reglas\n\n- Una\n";
  using sandbox = await Sandbox.create("T-13", OLD);
  expect((await sandbox.run(["install", "--all"])).code).toBe(0);
  sandbox.setOrigin(OLD.file("AGENTS.md", template));
  using list = sandbox.terminal(["list"]);
  expect((await list.finish()).text).toContain("Hay 1 skill nueva o distinta.");

  using terminal = await openMenu(sandbox);
  await terminal.waitFor("Actualizar skills (1)");
  await terminal.choose("Actualizar skills (1)");
  await terminal.waitFor("[x] AGENTS.md (nueva)");
  terminal.send(KEYS.enter);
  await waitQuestion(terminal, "¿Las actualizo?");
  await terminal.choose("Actualizar");
  expect((await terminal.finish()).code).toBe(0);
  expect(readFileSync(sandbox.path("AGENTS.md"), "utf8")).toBe(template);
  expect(readFileSync(sandbox.path("CLAUDE.md"), "utf8")).toBe("@AGENTS.md\n");
});
