import { expect, test } from "bun:test";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import manifest from "../package.json" with { type: "json" };
import { Origin } from "./support/origin.ts";
import { AGENTS, CLAUDE, Sandbox, runnableRelease } from "./support/sandbox.ts";
import { KEYS, type Terminal } from "./support/terminal.ts";

const REFERENCE = resolve(import.meta.dir, "../.tmp/reference/0.7.0/dper-stack-x86_64-linux");
const REFERENCE_VERSION = "0.7.0";
const SETTLE_LIMIT_MS = 8000;
const STABLE_MS = 40;

const NAMES = Array.from({ length: 22 }, (_, index) => `skill-${String(index).padStart(2, "0")}`);
const OLD = Origin.of(new Map(NAMES.map((name) => [`${name}/SKILL.md`, "# Una\n"])));
const NEWER = OLD.file("skill-01/SKILL.md", "# Dos\n").file("skill-99/SKILL.md", "# Nueva\n");

type Step = { wait: string; keys: string };
type Flow = { name: string; args: string[]; prepare: (sandbox: Sandbox) => void; steps: Step[] };

const { enter, down, up, space, right, left, home, end, pageUp, pageDown, escape, interrupt } =
  KEYS;

function presses(wait: string, ...keys: string[]): Step[] {
  return keys.map((key) => ({ wait, keys: key }));
}

const ANIMATED = /(?<!> )¿Qué quieres hacer\?/;
const TOOLS = "herramientas?";

const FLOWS: Flow[] = [
  {
    name: "elegir e instalar",
    args: [],
    prepare: () => undefined,
    steps: [
      ...presses("Actualizar a", down, down, down, down, up, up, up, enter),
      ...presses("instalar?", enter, down, space, end, space, down, up, pageUp, pageDown),
      ...presses("instalar?", right, left, home, up, home, "x", down, down, space, enter),
      ...presses(TOOLS, enter, down, space, right, left, right, enter),
    ],
  },
  {
    name: "actualizar",
    args: [],
    prepare: (sandbox) => {
      sandbox.setOrigin(NEWER);
    },
    steps: [
      ...presses("Actualizar skills (2)", up, enter),
      ...presses("actualizar?", left, enter, right, down, enter),
      ...presses("actualizo?", down, up, up, down, enter),
    ],
  },
  {
    name: "eliminar",
    args: [],
    prepare: (sandbox) => {
      sandbox.write(`${CLAUDE}/skill-02/SKILL.md`, "mi edición");
    },
    steps: [
      ...presses("Actualizar skills (1)", down, down, enter),
      ...presses("eliminar?", enter, down, down, space, enter),
      ...presses("elimino?", down, escape),
    ],
  },
  ...[escape, interrupt].map((key): Flow => ({
    name: `cancelar una lista con ${key === escape ? "Esc" : "Ctrl+C"}`,
    args: [],
    prepare: () => undefined,
    steps: [...presses("Actualizar a", enter), ...presses(TOOLS, enter, space, key)],
  })),
  ...[enter, down + enter, escape, interrupt].map((key, index): Flow => ({
    name: `conflictos, respuesta ${String(index + 1)}`,
    args: ["install", "skill-02", "skill-03"],
    prepare: (sandbox) => {
      sandbox.write(`${CLAUDE}/skill-02/SKILL.md`, "mi edición");
      sandbox.write(`${AGENTS}/skill-03/mio.md`, "mío");
    },
    steps: presses("con ellas?", down, up, key),
  })),
  {
    name: "salir",
    args: [],
    prepare: () => undefined,
    steps: presses("Actualizar a", down, down, down, enter),
  },
];

const SIZES = [
  [24, 80],
  [10, 80],
  [8, 40],
] as const;

type View = { text: string; styles: string[]; cursor: unknown };

function view(terminal: Terminal, sandbox: Sandbox, version: string, isAnimated: boolean): View {
  const cells = terminal.cells();
  const text = cells
    .map(({ letter }) => letter)
    .join("")
    .replaceAll(sandbox.root, "r".repeat(sandbox.root.length))
    .replaceAll(`tienes la ${version}`, "tienes la x.y.z")
    .replace(/DPER STACK_/, "DPER STACK ");
  if (isAnimated) return { text, styles: [], cursor: undefined };
  const styles = cells.map(({ letter, color, bold }) =>
    letter === " " ? "" : `${color}${bold ? " negrita" : ""}`,
  );
  return { text, styles, cursor: terminal.cursor() };
}

function flat(terminal: Terminal): string {
  return terminal
    .cells()
    .map(({ letter }) => letter)
    .join("");
}

async function prepare(flow: Flow, isReference: boolean): Promise<Sandbox> {
  const sandbox = await Sandbox.create("T-14", OLD);
  if (flow.name !== "elegir e instalar") {
    expect((await sandbox.run(["install", "--all"])).code).toBe(0);
  }
  sandbox.setRelease(runnableRelease("99.0.0"));
  flow.prepare(sandbox);
  if (isReference) {
    const program = join(sandbox.root, "programs/dper-stack");
    mkdirSync(dirname(program));
    copyFileSync(REFERENCE, program);
    sandbox.program = program;
  }
  return sandbox;
}

async function compare(
  flow: Flow,
  rows: number,
  cols: number,
  colorless: boolean,
): Promise<number> {
  using oldSandbox = await prepare(flow, true);
  using newSandbox = await prepare(flow, false);
  const open = (sandbox: Sandbox): Terminal =>
    sandbox.terminal(flow.args, {
      rows,
      cols,
      environment: {
        CURL_CA_BUNDLE: sandbox.github.environment.NODE_EXTRA_CA_CERTS,
        ...(colorless ? { NO_COLOR: "1" } : {}),
      },
    });
  using reference = open(oldSandbox);
  using current = open(newSandbox);
  const label = `${flow.name}, ${String(rows)} × ${String(cols)}, NO_COLOR ${String(colorless)}`;

  const expectSame = async (step: string, wait: string): Promise<void> => {
    const deadline = performance.now() + SETTLE_LIMIT_MS;
    let sameSince: number | undefined;
    for (;;) {
      const screens = [flat(reference), flat(current)];
      const isAnimated = !colorless && screens.some((screen) => ANIMATED.test(screen));
      const expected = view(reference, oldSandbox, REFERENCE_VERSION, isAnimated);
      const actual = view(current, newSandbox, manifest.version, isAnimated);
      const isReady = screens.every((screen) => screen.includes(wait));
      const now = performance.now();
      if (!isReady || !Bun.deepEquals(expected, actual)) sameSince = undefined;
      else sameSince ??= now;
      if (sameSince !== undefined && now - sameSince >= STABLE_MS) return;
      if (now > deadline) {
        const both = `--- ${REFERENCE_VERSION} ---\n${reference.screen()}\n--- nueva ---\n${current.screen()}`;
        newSandbox.record(`## DISTINTA: ${label}, ${step}\n${both}`);
        expect({ label, step, both, ...actual }).toEqual({ label, step, both, ...expected });
        throw new Error(`${label}, ${step}: no apareció «${wait}»\n${both}`);
      }
      await Bun.sleep(5);
    }
  };

  let compared = 0;
  for (const [index, { wait, keys }] of flow.steps.entries()) {
    await expectSame(`paso ${String(index + 1)}`, wait);
    compared++;
    if (index % 5 === 0) {
      newSandbox.record(
        `## ${label}, paso ${String(index + 1)}\n--- ${REFERENCE_VERSION} ---\n${reference.screen()}\n--- nueva ---\n${current.screen()}`,
      );
    }
    reference.send(keys);
    current.send(keys);
  }
  const [oldEnd, newEnd] = [await reference.finish(), await current.finish()];
  expect(newEnd.code).toBe(oldEnd.code);
  await expectSame("final", "");
  return compared + 1;
}

test("la 0.7.0 publicada está disponible para comparar", () => {
  expect(existsSync(REFERENCE)).toBe(true);
});

for (const [rows, cols] of SIZES) {
  for (const colorless of [false, true]) {
    test.concurrent(
      `${String(rows)} × ${String(cols)}, NO_COLOR ${String(colorless)}`,
      async () => {
        let compared = 0;
        for (const flow of FLOWS) compared += await compare(flow, rows, cols, colorless);
        expect(compared).toBeGreaterThan(80);
      },
    );
  }
}
