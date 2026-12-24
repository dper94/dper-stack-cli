import { expect, test } from "bun:test";
import { rmSync } from "node:fs";
import { Origin } from "./support/origin.ts";
import { AGENTS, CLAUDE, FOLDERS, LATEST_URL, SKILLS_URL, Sandbox } from "./support/sandbox.ts";
import { KEYS, type Terminal } from "./support/terminal.ts";

const ALL = ["alfa", "media", "zeta"];
const CANCELLED = "Cancelado. No se ha cambiado nada.";

async function openMenu(sandbox: Sandbox): Promise<Terminal> {
  const terminal = sandbox.terminal([]);
  await terminal.waitFor("Enter elegir");
  return terminal;
}

function downloads(sandbox: Sandbox): number {
  return sandbox.github.requests.filter(({ url }) => url === SKILLS_URL).length;
}

test("instala todas las skills", async () => {
  const origin = Origin.sample();
  using sandbox = await Sandbox.create("T-12", origin);
  sandbox.setAnswer(LATEST_URL, { kind: "hang" });
  using terminal = await openMenu(sandbox);
  expect(downloads(sandbox)).toBe(0);
  await terminal.choose("Instalar todas");
  const screen = await terminal.waitFor("continuar]");
  for (const line of [
    "[ ] claude       .claude/skills",
    "[ ] codex        .agents/skills",
    "[ ] antigravity  .agents/skills",
    "[ ] opencode     .agents/skills",
  ]) {
    expect(screen).toContain(line);
  }
  await terminal.acceptAllTools();
  const { code, text } = await terminal.finish();
  sandbox.record(text);
  expect(code).toBe(0);
  expect(text).toContain("> ¿Para qué herramientas? claude, codex, antigravity, opencode\n");
  expect(text).toContain(`Proyecto: ${sandbox.project}`);
  for (const folder of FOLDERS) {
    expect(sandbox.names(folder)).toEqual(ALL);
    for (const name of ALL) sandbox.expectInstalled(folder, name, origin);
  }
});

test("instala solo lo marcado y avisa de una lista vacía", async () => {
  const origin = Origin.sample();
  using sandbox = await Sandbox.create("T-12", origin);
  using terminal = await openMenu(sandbox);
  await terminal.choose("Elegir skills");
  const screen = await terminal.waitFor("continuar]");
  const positions = ALL.map((name) => screen.indexOf(`[ ] ${name}`));
  expect(positions.every((position) => position > 0)).toBe(true);
  expect(positions).toEqual(positions.toSorted((a, b) => a - b));

  terminal.send(KEYS.enter);
  await terminal.waitFor("# Marca al menos una skill");
  await terminal.toggle("zeta");
  terminal.send(KEYS.enter);
  await terminal.waitFor("¿Para qué herramientas?");
  terminal.send(KEYS.enter);
  await terminal.waitFor("# Marca al menos una herramienta");
  await terminal.toggle("opencode");
  terminal.send(KEYS.enter);
  expect((await terminal.finish()).code).toBe(0);
  expect(sandbox.names(AGENTS)).toEqual(["zeta"]);
  sandbox.expectInstalled(AGENTS, "zeta", origin);
  expect(sandbox.exists(".claude")).toBe(false);

  using several = await Sandbox.create("T-12", origin);
  using second = await openMenu(several);
  await second.choose("Elegir skills");
  await second.waitFor("¿Qué skills quieres instalar?");
  await second.toggle("alfa");
  await second.toggle("media");
  second.send(KEYS.enter);
  await second.acceptAllTools();
  expect((await second.finish()).code).toBe(0);
  for (const folder of FOLDERS) expect(several.names(folder)).toEqual(["alfa", "media"]);
});

test.each([
  ["Esc", KEYS.escape],
  ["Ctrl+C", KEYS.interrupt],
])("%s cancela en cada paso sin cambios", async (_, key) => {
  for (const step of ["menú", "skills", "herramientas"]) {
    using sandbox = await Sandbox.create("T-12", Origin.sample());
    sandbox.write("archivo.txt", "intacto");
    const before = sandbox.snapshot();
    using terminal = await openMenu(sandbox);
    if (step !== "menú") {
      await terminal.choose("Elegir skills");
      await terminal.waitFor("¿Qué skills quieres instalar?");
    }
    if (step === "herramientas") {
      await terminal.toggle("alfa");
      terminal.send(KEYS.enter);
      await terminal.waitFor("¿Para qué herramientas?");
    }
    terminal.send(key);
    const { code, text } = await terminal.finish();
    expect(code).toBe(0);
    expect(text).toEndWith(CANCELLED);
    expect(sandbox.snapshot()).toEqual(before);
  }
});

test("Ctrl+C durante la descarga cancela desde el menú y desde la orden", async () => {
  for (const args of [[], ["install", "--all"]]) {
    using sandbox = await Sandbox.create("T-12", Origin.sample());
    sandbox.setAnswer(SKILLS_URL, { kind: "hang" });
    using terminal = sandbox.terminal(args);
    if (args.length === 0) await terminal.choose("Instalar todas");
    await terminal.waitFor("Descargando");
    while (downloads(sandbox) === 0) await Bun.sleep(1);
    terminal.send(KEYS.interrupt);
    const { code, text } = await terminal.finish();
    expect(code).toBe(0);
    expect(text).toEndWith(CANCELLED);
    expect(text).not.toContain("Error");
    expect(sandbox.snapshot().size).toBe(0);
  }
});

const ANSWERS = ["Reemplazar", "Conservar las mías", KEYS.escape, KEYS.interrupt];

test.each([true, false])("resuelve los conflictos (desde el menú: %p)", async (fromMenu) => {
  const origin = Origin.sample();
  for (const answer of ANSWERS) {
    using sandbox = await Sandbox.create("T-12", origin);
    expect((await sandbox.run(["install", "--all"])).code).toBe(0);
    sandbox.write(`${CLAUDE}/alfa/SKILL.md`, "mi edición");
    sandbox.write(`${AGENTS}/media/mio.md`, "archivo mío");
    rmSync(sandbox.path(`${CLAUDE}/zeta`), { recursive: true });
    const before = sandbox.snapshot();

    using terminal = sandbox.terminal(fromMenu ? [] : ["install", "--all"]);
    if (fromMenu) {
      await terminal.choose("Instalar todas");
      await terminal.acceptAllTools();
    }
    const screen = await terminal.waitUntil(
      "la pregunta completa",
      (text) => text.includes("¿Qué hago con ellas?") && text.includes("Conservar las mías"),
    );
    expect(screen).toContain(".claude/skills/alfa");
    expect(screen).toContain(".agents/skills/media");
    expect(sandbox.snapshot()).toEqual(before);

    if (answer.length > 1) await terminal.choose(answer);
    else terminal.send(answer);
    const { code, text } = await terminal.finish();
    sandbox.record(text);
    expect(code).toBe(0);
    expect(text.match(/¿Qué hago con ellas\?/g)).toHaveLength(1);
    if (answer === "Reemplazar") {
      expect(text.match(/reemplazada /g)).toHaveLength(2);
      for (const folder of FOLDERS) {
        for (const name of ALL) sandbox.expectInstalled(folder, name, origin);
      }
    } else if (answer === "Conservar las mías") {
      expect(text.match(/omitida /g)).toHaveLength(2);
      expect(text.match(/nueva /g)).toHaveLength(1);
      sandbox.expectInstalled(CLAUDE, "zeta", origin);
      const after = sandbox.snapshot();
      for (const [path, state] of before) {
        if (path.endsWith(".md")) expect(after.get(path)).toBe(state);
      }
    } else {
      expect(text).toEndWith(CANCELLED);
      expect(sandbox.snapshot()).toEqual(before);
    }
    sandbox.expectNoStaging();
  }
});
