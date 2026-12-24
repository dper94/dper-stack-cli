import { StringDecoder } from "node:string_decoder";
import { Failure } from "../failure.ts";
import { parseKeys, type Key } from "./keys.ts";

const typedAhead: Key[] = [];

export class Keyboard implements Disposable {
  readonly #decoder = new StringDecoder("utf8");
  #unfinished = "";
  #closed = false;
  #wake: (() => void) | undefined;

  constructor() {
    process.stdin.setRawMode(true);
    process.stdin.on("data", this.#receive);
    process.stdin.on("end", this.#close);
    process.stdin.resume();
    process.on("SIGWINCH", this.#notify);
  }

  [Symbol.dispose](): void {
    process.off("SIGWINCH", this.#notify);
    process.stdin.off("data", this.#receive);
    process.stdin.off("end", this.#close);
    process.stdin.pause();
    process.stdin.setRawMode(false);
  }

  async read(): Promise<Key> {
    for (;;) {
      const key = await this.poll();
      if (key !== undefined) return key;
    }
  }

  async poll(limitMs?: number): Promise<Key | undefined> {
    if (typedAhead.length === 0 && !this.#closed) await this.#waitForChange(limitMs);
    const key = typedAhead.shift();
    if (key === undefined && this.#closed) throw new Failure({ kind: "terminalClosed" });
    return key;
  }

  async #waitForChange(limitMs: number | undefined): Promise<void> {
    const { promise, resolve } = Promise.withResolvers<undefined>();
    this.#wake = () => {
      resolve(undefined);
    };
    const timer = limitMs === undefined ? undefined : setTimeout(this.#wake, limitMs);
    await promise;
    clearTimeout(timer);
    this.#wake = undefined;
  }

  readonly #receive = (data: Buffer): void => {
    const { keys, rest } = parseKeys(this.#unfinished + this.#decoder.write(data));
    this.#unfinished = rest;
    typedAhead.push(...keys);
    this.#notify();
  };

  readonly #close = (): void => {
    this.#closed = true;
    this.#notify();
  };

  readonly #notify = (): void => {
    this.#wake?.();
  };
}
