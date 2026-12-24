import { dlopen, read } from "bun:ffi";
import { getSystemErrorName } from "node:util";

const RENAMEAT2 = 316;
const CURRENT_FOLDER = -100;
const FLAGS = { noReplace: 1, exchange: 2 } as const;

type Glibc = ReturnType<typeof openGlibc>;

let glibc: Glibc | undefined;

export class SystemError extends Error {
  readonly code: string;

  constructor(code: string) {
    super(code);
    this.code = code;
  }
}

export function renameAtomically(from: string, to: string, mode: keyof typeof FLAGS): void {
  glibc ??= openGlibc();
  const { syscall, __errno_location: errnoLocation } = glibc.symbols;
  const [source, target] = [nullTerminated(from), nullTerminated(to)];
  const result = syscall(RENAMEAT2, CURRENT_FOLDER, source, CURRENT_FOLDER, target, FLAGS[mode]);
  if (Number(result) === 0) return;
  const location = errnoLocation();
  if (location === null) throw new Error("glibc no indicó el motivo del fallo");
  throw new SystemError(getSystemErrorName(-read.i32(location)));
}

function openGlibc() {
  return dlopen("libc.so.6", {
    syscall: { args: ["i64", "i32", "buffer", "i32", "buffer", "u32"], returns: "i64" },
    __errno_location: { args: [], returns: "ptr" },
  });
}

function nullTerminated(path: string): Uint8Array {
  return Buffer.from(`${path}\0`);
}
