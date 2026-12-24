import { writeFileSync } from "node:fs";

export function print(text: string): void {
  write(process.stdout.fd, text);
}

export function printError(text: string): void {
  write(process.stderr.fd, text);
}

function write(descriptor: number, text: string): void {
  try {
    writeFileSync(descriptor, text);
  } catch (error) {
    if (!isClosedPipe(error)) throw error;
  }
}

function isClosedPipe(error: unknown): boolean {
  return error instanceof Error && "code" in error && error.code === "EPIPE";
}
