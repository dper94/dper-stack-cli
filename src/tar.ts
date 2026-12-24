import { gunzipSync } from "node:zlib";

export type TarEntry =
  | { kind: "file"; path: string; contents: Uint8Array; executable: boolean }
  | { kind: "other"; path: string };

export class DamagedArchive extends Error {}

const BLOCK = 512;
const MAX_UNPACKED_BYTES = 512 * 1024 * 1024;
const OWNER_CAN_EXECUTE = 0o100;

export function readTarGz(archive: Uint8Array): TarEntry[] {
  return readTar(unpack(archive));
}

function unpack(archive: Uint8Array): Uint8Array {
  try {
    return gunzipSync(archive, { maxOutputLength: MAX_UNPACKED_BYTES });
  } catch (cause) {
    throw new DamagedArchive("la descarga está incompleta o dañada", { cause });
  }
}

function readTar(tar: Uint8Array): TarEntry[] {
  const entries: TarEntry[] = [];
  let longPath: Uint8Array | undefined;
  let longSize: number | undefined;
  let position = 0;
  while (position < tar.length) {
    const header = slice(tar, position, BLOCK);
    if (header.every((byte) => byte === 0)) break;
    checkHeader(header);
    const type = String.fromCharCode(header[156] ?? 0);
    const size = longSize ?? readNumber(header.subarray(124, 136));
    const contents = slice(tar, position + BLOCK, size);
    position += BLOCK + Math.ceil(size / BLOCK) * BLOCK;

    if (type === "g" || type === "K") continue;
    if (type === "L") {
      longPath = untilNull(contents);
      continue;
    }
    if (type === "x") {
      const records = readRecords(contents);
      longPath = records.get("path") ?? longPath;
      const recordedSize = records.get("size");
      longSize = recordedSize && parseDecimal(recordedSize);
      continue;
    }
    const path = decode(longPath ?? headerPath(header));
    longPath = undefined;
    longSize = undefined;
    if (type === "5") continue;
    if (path === undefined) throw new DamagedArchive("contiene un nombre de archivo no válido");
    if (type === "0" || type === "\0") {
      const executable = (readNumber(header.subarray(100, 108)) & OWNER_CAN_EXECUTE) !== 0;
      entries.push({ kind: "file", path, contents, executable });
    } else {
      entries.push({ kind: "other", path });
    }
  }
  return entries;
}

function slice(tar: Uint8Array, start: number, length: number): Uint8Array {
  if (start + length > tar.length) throw new DamagedArchive("la descarga está incompleta");
  return tar.subarray(start, start + length);
}

function checkHeader(header: Uint8Array): void {
  const sum = header.reduce(
    (total, byte, index) => total + (index >= 148 && index < 156 ? 0x20 : byte),
    0,
  );
  if (sum !== readNumber(header.subarray(148, 156))) {
    throw new DamagedArchive("la descarga está dañada");
  }
}

function readNumber(field: Uint8Array): number {
  const text = Buffer.from(untilNull(field)).toString("latin1").trim();
  if (text === "") return 0;
  if (!/^[0-7]+$/.test(text)) throw new DamagedArchive("la descarga está dañada");
  return Number.parseInt(text, 8);
}

function parseDecimal(field: Uint8Array): number {
  const size = Number(Buffer.from(field).toString("latin1"));
  if (!Number.isSafeInteger(size) || size < 0) throw new DamagedArchive("la descarga está dañada");
  return size;
}

function headerPath(header: Uint8Array): Uint8Array {
  const name = untilNull(header.subarray(0, 100));
  const isPosix = Buffer.from(header.subarray(257, 263)).toString("latin1") === "ustar\0";
  const prefix = isPosix ? untilNull(header.subarray(345, 500)) : new Uint8Array();
  return prefix.length === 0 ? name : Buffer.concat([prefix, Buffer.from("/"), name]);
}

function readRecords(contents: Uint8Array): Map<string, Uint8Array> {
  const bytes = Buffer.from(contents);
  const records = new Map<string, Uint8Array>();
  let position = 0;
  while (position < bytes.length) {
    const space = bytes.indexOf(" ", position);
    const length = space === -1 ? 0 : parseDecimal(bytes.subarray(position, space));
    const equals = bytes.indexOf("=", space);
    const end = position + length;
    if (length === 0 || end > bytes.length || equals === -1 || equals >= end) {
      throw new DamagedArchive("la descarga está dañada");
    }
    records.set(bytes.toString("utf8", space + 1, equals), bytes.subarray(equals + 1, end - 1));
    position = end;
  }
  return records;
}

function untilNull(field: Uint8Array): Uint8Array {
  const end = field.indexOf(0);
  return end === -1 ? field : field.subarray(0, end);
}

function decode(bytes: Uint8Array): string | undefined {
  try {
    return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);
  } catch {
    return undefined;
  }
}
