import { Terminal as Emulator } from "@xterm/headless";

const LIMIT_MS = 20_000;
const POLL_MS = 5;

type Settings = { cwd: string; env: Record<string, string>; rows?: number; cols?: number };

export type Finished = { code: number | null; text: string };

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
    this.#process = Bun.spawn(command, { cwd, env, terminal: this.#terminal });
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
