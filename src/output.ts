import { writeSync } from "node:fs";

const STDOUT = 1;
const STDERR = 2;
const FULL_PIPE_WAIT_MS = 1;

export function print(text: string): void {
  writeAll(STDOUT, Buffer.from(text));
}

export function printError(text: string): void {
  writeAll(STDERR, Buffer.from(text));
}

function writeAll(descriptor: number, bytes: Uint8Array): void {
  for (let written = 0; written < bytes.length;) {
    try {
      written += writeSync(descriptor, bytes, written);
    } catch (error) {
      const code = error instanceof Error && "code" in error ? error.code : undefined;
      if (code === "EPIPE") return;
      if (code !== "EAGAIN") throw error;
      Bun.sleepSync(FULL_PIPE_WAIT_MS);
    }
  }
}
