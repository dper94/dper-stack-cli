import { Terminal as Emulator } from "@xterm/headless";

export const KEYS = {
  enter: "\r",
  escape: "\x1b",
  interrupt: "\x03",
  up: "\x1b[A",
  down: "\x1b[B",
  right: "\x1b[C",
  left: "\x1b[D",
  home: "\x1b[H",
  end: "\x1b[F",
  pageUp: "\x1b[5~",
  pageDown: "\x1b[6~",
  space: " ",
} as const;

export type Color = "default" | `indexed ${string}` | `rgb ${string}`;

export type Cell = { row: number; column: number; letter: string; color: Color; bold: boolean };

const LIMIT_MS = 20_000;
const POLL_MS = 5;

type Settings = { cwd: string; env: Record<string, string>; rows?: number; cols?: number };

export type Finished = { code: number | null; text: string };

function findCursorLine(screen: string): string {
  const lines = screen.split("\n");
  const question = lines.findLastIndex((line) => line.includes("¿") && !line.includes("> ¿"));
  const start = lines[question]?.indexOf("¿");
  if (start === undefined) return "";
  return (
    lines
      .slice(question)
      .map((line) => line.slice(start))
      .find((line) => line.startsWith("> ")) ?? ""
  );
}

export class Terminal implements Disposable {
  readonly started = performance.now();
  readonly #emulator: Emulator;
  readonly #terminal: Bun.Terminal;
  readonly #process: Bun.Subprocess;
  readonly #closed: Promise<void>;
  readonly #initialModes: readonly number[];
  #cursorHidden = false;

  constructor(command: string[], { cwd, env, rows = 24, cols = 80 }: Settings) {
    this.#emulator = new Emulator({ rows, cols, scrollback: 10_000, allowProposedApi: true });
    this.#trackCursor();
    const { promise, resolve } = Promise.withResolvers<void>();
    this.#closed = promise;
    this.#terminal = new Bun.Terminal({
      rows,
      cols,
      data: (_, data) => {
        this.#emulator.write(new Uint8Array(data));
      },
      exit: () => {
        resolve();
      },
    });
    this.#initialModes = this.#modes();
    this.#process = Bun.spawn(["setsid", "--ctty", "--wait", ...command], {
      cwd,
      env,
      terminal: this.#terminal,
    });
  }

  [Symbol.dispose](): void {
    if (this.#process.exitCode === null) this.#process.kill("SIGKILL");
    this.#terminal.close();
    this.#emulator.dispose();
  }

  screen(): string {
    const { baseY } = this.#emulator.buffer.active;
    return this.#lines(baseY).join("\n").trimEnd();
  }

  cells(): Cell[] {
    const { baseY } = this.#emulator.buffer.active;
    return Array.from({ length: this.#emulator.rows }, (_, row) => {
      const line = this.#emulator.buffer.active.getLine(baseY + row);
      return Array.from({ length: this.#emulator.cols }, (__, column): Cell => {
        const cell = line?.getCell(column);
        const value = cell?.getFgColor() ?? 0;
        let color: Color = "default";
        if (cell?.isFgPalette() === true) color = `indexed ${String(value)}`;
        if (cell?.isFgRGB() === true) color = `rgb ${value.toString(16).padStart(6, "0")}`;
        const letter = cell?.getChars() ?? "";
        return { row, column, letter: letter || " ", color, bold: cell?.isBold() !== 0 };
      });
    }).flat();
  }

  colors(firstRow: number, lastRow: number): Map<string, Color> {
    return new Map(
      this.cells()
        .filter(({ row, letter }) => row >= firstRow && row < lastRow && letter !== " ")
        .map(({ row, column, color }) => [`${String(row)},${String(column)}`, color]),
    );
  }

  cursor(): { row: number; column: number; hidden: boolean } {
    const { cursorX, cursorY } = this.#emulator.buffer.active;
    return { row: cursorY, column: cursorX, hidden: this.#cursorHidden };
  }

  resize(rows: number, cols: number): void {
    this.#emulator.resize(cols, rows);
    this.#terminal.resize(cols, rows);
  }

  async moveTo(option: string): Promise<void> {
    for (let step = 0; step < 30; step++) {
      const line = await this.#cursorLine();
      if (line.includes(option)) return;
      this.send(KEYS.down);
      await this.waitUntil("el cursor se mueve", (screen) => findCursorLine(screen) !== line);
    }
    throw new Error(`no se encontró la opción ${option}\n${this.screen()}`);
  }

  async choose(option: string): Promise<void> {
    await this.moveTo(option);
    this.send(KEYS.enter);
  }

  async toggle(option: string): Promise<void> {
    await this.moveTo(option);
    const line = await this.#cursorLine();
    this.send(KEYS.space);
    await this.waitUntil("cambia la casilla", (screen) => findCursorLine(screen) !== line);
  }

  async acceptAllTools(): Promise<void> {
    await this.waitUntil(
      "las herramientas sin marcar",
      (screen) =>
        screen.includes("¿Para qué herramientas?") &&
        screen.includes("[ ] claude") &&
        !screen.includes("[x]"),
    );
    this.send(KEYS.right);
    await this.waitUntil(
      "las herramientas marcadas",
      (screen) => screen.includes("[x] claude") && !screen.includes("[ ]"),
    );
    this.send(KEYS.enter);
  }

  async #cursorLine(): Promise<string> {
    return findCursorLine(
      await this.waitUntil("el cursor", (screen) => findCursorLine(screen) !== ""),
    );
  }

  send(keys: string): void {
    this.#terminal.write(keys);
  }

  async waitUntil(what: string, condition: (screen: string) => boolean): Promise<string> {
    const deadline = performance.now() + LIMIT_MS;
    for (;;) {
      const screen = this.screen();
      if (condition(screen)) return screen;
      if (performance.now() > deadline) {
        throw new Error(`no apareció: ${what}\n--- pantalla ---\n${screen}`);
      }
      await Bun.sleep(POLL_MS);
    }
  }

  async waitFor(text: string): Promise<string> {
    return await this.waitUntil(text, (screen) => screen.includes(text));
  }

  async finish(): Promise<Finished> {
    const timeout = Bun.sleep(LIMIT_MS).then(() => "timeout" as const);
    if ((await Promise.race([this.#process.exited, timeout])) === "timeout") {
      throw new Error(`el programa no terminó\n${this.screen()}`);
    }
    const finalModes = this.#modes();
    await Promise.race([this.#closed, Bun.sleep(100)]);
    await new Promise<void>((resolve) => {
      this.#emulator.write("", resolve);
    });
    if (!Bun.deepEquals(finalModes, this.#initialModes)) {
      throw new Error("la terminal no volvió a su estado normal");
    }
    if (this.#emulator.buffer.active.type !== "normal") {
      throw new Error("no volvió a la pantalla normal");
    }
    if (this.#cursorHidden) throw new Error("el cursor quedó oculto");
    return { code: this.#process.exitCode, text: this.#lines(0).join("\n").trimEnd() };
  }

  #lines(from: number): string[] {
    const buffer = this.#emulator.buffer.active;
    return Array.from(
      { length: buffer.length - from },
      (_, row) => buffer.getLine(from + row)?.translateToString(true) ?? "",
    );
  }

  #modes(): readonly number[] {
    const { inputFlags, outputFlags, localFlags, controlFlags } = this.#terminal;
    return [inputFlags, outputFlags, localFlags, controlFlags];
  }

  #trackCursor(): void {
    for (const [final, hidden] of [
      ["h", false],
      ["l", true],
    ] as const) {
      this.#emulator.parser.registerCsiHandler({ prefix: "?", final }, (parameters) => {
        if (parameters.includes(25)) this.#cursorHidden = hidden;
        return false;
      });
    }
  }
}
