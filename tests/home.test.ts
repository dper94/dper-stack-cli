import { expect, test } from "bun:test";
import BRAIN from "../assets/brain.txt" with { type: "text" };
import SMALL_BRAIN from "../assets/brain-small.txt" with { type: "text" };
import { Origin } from "./support/origin.ts";
import { AGENTS, SKILLS_URL, Sandbox, runnableRelease } from "./support/sandbox.ts";
import { KEYS, type Color, type Terminal } from "./support/terminal.ts";

const LARGE_LINES = BRAIN.trimEnd().split("\n");
const SMALL_LINES = SMALL_BRAIN.trimEnd().split("\n");
const ROWS = LARGE_LINES.length;
const TITLE = "DPER STACK";
const TRUE_COLOR = { COLORTERM: "truecolor" };
const NO_COLOR = { NO_COLOR: "1" };
const OPTIONS = ["Instalar todas", "Elegir skills", "Salir"];

function has(screen: string, drawing: readonly string[]): boolean {
  return drawing.every((line) => screen.includes(line.trimEnd()));
}

function rgb(color: Color): [number, number, number] {
  const value = Number.parseInt(/^rgb (\w{6})$/.exec(color)?.[1] ?? "", 16);
  if (Number.isNaN(value)) throw new Error(`letra sin color: ${color}`);
  return [value >> 16, (value >> 8) & 255, value & 255];
}

async function leave(terminal: Terminal): Promise<void> {
  terminal.send(KEYS.escape);
  expect((await terminal.finish()).code).toBe(0);
}

test("aparece en menos de 500 ms con las consultas en curso", async () => {
  using sandbox = await Sandbox.create("T-11", Origin.sample());
  expect((await sandbox.run(["install", "--all"])).code).toBe(0);
  for (const url of [SKILLS_URL, "https://github.com/dper94/dper-stack-cli/releases/latest"]) {
    sandbox.setAnswer(url, { kind: "hang" });
  }
  for (let attempt = 0; attempt < 3; attempt++) {
    using terminal = sandbox.terminal([]);
    const screen = await terminal.waitFor("Enter elegir");
    const elapsed = performance.now() - terminal.started;
    sandbox.record(`Menú visible en ${elapsed.toFixed(0)} ms\n${screen}`);
    expect(elapsed).toBeLessThan(500);
    expect(has(screen, LARGE_LINES)).toBe(true);
    await terminal.choose("Salir");
    expect((await terminal.finish()).code).toBe(0);
  }
});

test("sin terminal explica cómo usarlo", async () => {
  using sandbox = await Sandbox.create("T-11", Origin.sample());
  expect(await sandbox.run([])).toEqual({
    code: 1,
    stdout: "",
    stderr: "Error: el menú necesita una terminal interactiva. Usa «dper-stack install».\n",
  });
});

test("el cerebro cambia de color sin moverse", async () => {
  using sandbox = await Sandbox.create("T-11", Origin.sample());
  using terminal = sandbox.terminal([], { environment: TRUE_COLOR });
  const first = await terminal.waitFor("Enter elegir");
  let previous: Map<string, Color> | undefined;
  for (let frame = 0; frame < 4; frame++) {
    const colors = terminal.colors(0, ROWS);
    expect(colors).not.toEqual(previous ?? new Map());
    previous = colors;
    const present = [...colors.values()].map(rgb);
    for (const [red, green, blue] of [
      [255, 0, 255],
      [138, 60, 255],
      [255, 105, 180],
    ] as const) {
      const nearest = Math.min(
        ...present.map(([r, g, b]) => Math.abs(r - red) + Math.abs(g - green) + Math.abs(b - blue)),
      );
      expect(nearest).toBeLessThan(40);
    }
    await Bun.sleep(300);
  }
  const drawing = (screen: string): string[] => screen.split("\n").slice(0, ROWS);
  expect(drawing(terminal.screen())).toEqual(drawing(first));

  terminal.resize(12, 80);
  await terminal.waitUntil(
    "el menú sin el cerebro grande",
    (screen) => screen.includes("Enter elegir") && !screen.includes("~~~~"),
  );
  terminal.resize(24, 80);
  await terminal.waitUntil("el cerebro de nuevo", (screen) =>
    Bun.deepEquals(drawing(screen), drawing(first)),
  );
  await leave(terminal);

  using indexed = sandbox.terminal([]);
  await indexed.waitFor("Enter elegir");
  const before = indexed.colors(0, ROWS);
  expect([...before.values()].every((color) => color.startsWith("indexed "))).toBe(true);
  await Bun.sleep(500);
  expect(indexed.colors(0, ROWS)).not.toEqual(before);
  await leave(indexed);

  using still = sandbox.terminal([], { environment: NO_COLOR });
  expect(drawing(await still.waitFor("Enter elegir"))).toEqual(drawing(first));
  expect(new Set(still.colors(0, 24).values())).toEqual(new Set<Color>(["default"]));
  await leave(still);
});

test("ninguna letra del cerebro comparte color con la siguiente", async () => {
  using sandbox = await Sandbox.create("T-11", Origin.sample());
  for (const [rows, drawing] of [
    [24, LARGE_LINES],
    [12, SMALL_LINES],
  ] as const) {
    using terminal = sandbox.terminal([], { environment: TRUE_COLOR, rows });
    await terminal.waitFor(TITLE);
    const width = rows === 24 ? 80 : Math.max(...drawing.map((line) => line.length));
    for (let frame = 0; frame < 40; frame++) {
      const colors = terminal.colors(0, drawing.length);
      for (const [position, color] of colors) {
        const [row = 0, column = 0] = position.split(",").map(Number);
        const next = colors.get(`${String(row)},${String(column + 1)}`);
        if (column < width && next === color) throw new Error(`${position} repite ${color}`);
      }
      expect(has(terminal.screen(), drawing)).toBe(true);
      await Bun.sleep(50);
    }
    await leave(terminal);
  }
});

test("el título se escribe poco a poco y su cursor parpadea", async () => {
  const row = ROWS + 1;
  using sandbox = await Sandbox.create("T-11", Origin.sample());
  using terminal = sandbox.terminal([], { environment: TRUE_COLOR });
  await terminal.waitFor("Enter elegir");
  const title = (): string => (terminal.screen().split("\n")[row] ?? "").trim();
  const steps = [title()];
  while (!title().startsWith(TITLE)) {
    expect(performance.now() - terminal.started).toBeLessThan(2000);
    if (title() !== steps.at(-1)) steps.push(title());
    await Bun.sleep(10);
  }
  sandbox.record(steps.join("\n"));
  expect(steps.length).toBeGreaterThanOrEqual(5);
  let written = "";
  for (const step of steps.filter((text) => text.endsWith("_"))) {
    const next = step.slice(0, -1);
    expect(TITLE).toStartWith(next);
    expect(next).toStartWith(written.trimEnd());
    written = next;
  }

  const colors = terminal.colors(row, row + 1);
  expect(colors.size).toBeGreaterThanOrEqual(9);
  for (const [red, green, blue] of [...colors.values()].map(rgb)) {
    expect(red >= 138 && green <= 105 && blue >= 180).toBe(true);
  }
  await terminal.waitUntil("el cursor se apaga", (screen) => !screen.includes("STACK_"));
  await terminal.waitUntil("el cursor se enciende", (screen) => screen.includes("STACK_"));
  expect(terminal.colors(row, row + 1)).not.toEqual(colors);
  await leave(terminal);

  using still = sandbox.terminal([], { environment: NO_COLOR });
  await still.waitFor("Enter elegir");
  expect((still.screen().split("\n")[row] ?? "").trim()).toBe(TITLE);
  await leave(still);
});

test("cabe en terminales pequeñas y se desplaza", async () => {
  using plain = await Sandbox.create("T-11", Origin.sample());
  using narrow = plain.terminal([], { rows: 24, cols: 50 });
  const screen = await narrow.waitFor("Enter elegir");
  expect(screen).not.toContain("~~~~");
  for (const option of OPTIONS) expect(screen).toContain(option);
  await leave(narrow);

  const names = Array.from({ length: 20 }, (_, index) => `skill-${String(index).padStart(2, "0")}`);
  const origin = Origin.of(new Map(names.map((name) => [`${name}/SKILL.md`, "# Skill\n"])));
  await Promise.all(
    [
      [12, 80],
      [8, 80],
      [6, 80],
      [12, 45],
      [8, 45],
    ].map(async ([rows = 0, cols = 0]) => {
      await walkSmallTerminal(origin, names, rows, cols);
    }),
  );
});

async function walkSmallTerminal(
  origin: Origin,
  names: string[],
  rows: number,
  cols: number,
): Promise<void> {
  using sandbox = await Sandbox.create("T-11", origin);
  sandbox.write(".claude/skills/ajena/SKILL.md", "ajena");
  sandbox.setRelease(runnableRelease("99.0.0"));
  using terminal = sandbox.terminal([], { environment: NO_COLOR, rows, cols });
  await terminal.waitFor("Actualizar a");
  const main = ["Instalar todas", "Elegir skills", "Eliminar skills", "Salir", "Actualizar a"];
  for (const option of [...main, ...main.slice(0, 2)]) {
    const screen = await terminal.waitFor(`> ${option}`);
    expect(main.filter((name) => screen.includes(`> ${name}`))).toHaveLength(1);
    expect(screen).toContain("¿Qué quieres hacer?");
    expect(screen).toContain("mover · Enter");
    terminal.send(KEYS.down);
  }
  await terminal.waitFor("> Eliminar skills");
  terminal.send(KEYS.up);
  await terminal.waitFor("> Elegir skills");
  terminal.send(KEYS.enter);

  await terminal.waitFor("> [ ] skill-00");
  terminal.send(KEYS.enter);
  await terminal.waitFor("Marca al menos una skill");
  const visit = async (key: string, name: string): Promise<void> => {
    terminal.send(key);
    const screen = await terminal.waitFor(`> [ ] ${name}`);
    const question = screen.indexOf("¿Qué skills quieres instalar?");
    expect(question).toBeGreaterThanOrEqual(0);
    expect(screen.slice(question).match(/^> /gm)).toHaveLength(1);
    for (const other of names) expect(screen.split(other).length).toBeLessThanOrEqual(2);
  };
  for (const name of names.slice(1)) await visit(KEYS.down, name);
  for (const name of names.slice(0, -1).reverse()) await visit(KEYS.up, name);
  sandbox.record(`## ${String(rows)} × ${String(cols)}\n${terminal.screen()}`);

  await terminal.toggle("skill-17");
  terminal.send(KEYS.enter);
  await terminal.acceptAllTools();
  expect((await terminal.finish()).code).toBe(0);
  expect(sandbox.names(AGENTS)).toEqual(["skill-17"]);
}

async function outdated(): Promise<Sandbox> {
  const sandbox = await Sandbox.create("T-11", Origin.sample());
  expect((await sandbox.run(["install", "--all"])).code).toBe(0);
  sandbox.write(".claude/skills/alfa/SKILL.md", "mi edición");
  sandbox.setRelease(runnableRelease("99.0.0"));
  return sandbox;
}

test("en terminales bajas muestra el cerebro pequeño junto al menú", async () => {
  using sandbox = await outdated();
  for (const rows of [10, 15, 23]) {
    using terminal = sandbox.terminal([], { rows });
    await terminal.waitFor("Actualizar a 99.0.0");
    await terminal.waitFor("Actualizar skills (1)");
    const screen = await terminal.waitFor(TITLE);
    expect(has(screen, SMALL_LINES)).toBe(true);
    for (const text of [
      "Hay una versión nueva: 99.0.0 (tienes la",
      "¿Qué quieres hacer?",
      "> Instalar todas",
      "Elegir skills",
      "Eliminar skills",
      "Salir",
      "Esc cancelar]",
    ]) {
      expect(screen).toContain(text);
    }
    const colors = terminal.colors(0, 9);
    expect(new Set(colors.values()).size).toBeGreaterThan(5);
    await terminal.waitUntil(
      "cambian los colores",
      () => !Bun.deepEquals(terminal.colors(0, 9), colors),
    );
    await leave(terminal);
  }
});

test("se adapta al cambiar el tamaño de la terminal", async () => {
  using sandbox = await outdated();
  using terminal = sandbox.terminal([], { environment: NO_COLOR, rows: 9 });
  await terminal.waitFor("Actualizar a 99.0.0");
  await terminal.waitFor("Actualizar skills (1)");
  for (const option of ["Elegir skills", "Eliminar skills", "Salir", "Actualizar a"]) {
    terminal.send(KEYS.down);
    const screen = await terminal.waitFor(`> ${option}`);
    expect(has(screen, SMALL_LINES)).toBe(true);
    expect(screen).toContain(TITLE);
  }
  for (const [rows, cols, large, small] of [
    [24, 80, true, false],
    [12, 80, false, true],
    [8, 80, false, false],
    [12, 60, false, false],
    [12, 80, false, true],
    [24, 80, true, false],
  ] as const) {
    terminal.resize(rows, cols);
    const screen = await terminal.waitUntil(
      `la disposición de ${String(rows)} × ${String(cols)}`,
      (text) =>
        has(text, LARGE_LINES) === large &&
        has(text, SMALL_LINES) === small &&
        (large || small || !text.includes("||")) &&
        text.includes("> Actualizar a"),
    );
    expect(screen.match(/¿Qué quieres hacer\?/g)).toHaveLength(1);
    expect(screen.match(/> Actualizar a/g)).toHaveLength(1);
  }
  await leave(terminal);
});
