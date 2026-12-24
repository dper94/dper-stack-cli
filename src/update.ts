import { createHash, randomBytes } from "node:crypto";
import {
  closeSync,
  fchmodSync,
  fsyncSync,
  openSync,
  realpathSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { gunzipSync } from "node:zlib";
import { Cancelled, Failure, type UpdateProblem } from "./failure.ts";
import { GithubError, download, redirectTarget, type GithubUrl } from "./github.ts";
import type { Interruption } from "./interruption.ts";
import manifest from "../package.json" with { type: "json" };

export const CLI_REPOSITORY = "dper94/dper-stack-cli";

const RELEASES = `https://github.com/${CLI_REPOSITORY}/releases` as const;
const PROGRAM = "dper-stack-x86_64-linux";
const COMPRESSED = `${PROGRAM}.gz`;
const CHECKSUM = `${PROGRAM}.sha256`;
const MAX_PROGRAM_BYTES = 512 * 1024 * 1024;

export type Version = { major: number; minor: number; patch: number };

export const installedVersion = readInstalledVersion();

export function parseVersion(text: string): Version | undefined {
  const [, major, minor, patch] = /^(\d+)\.(\d+)\.(\d+)$/.exec(text) ?? [];
  if (major === undefined || minor === undefined || patch === undefined) return undefined;
  return { major: Number(major), minor: Number(minor), patch: Number(patch) };
}

export function formatVersion({ major, minor, patch }: Version): string {
  return [major, minor, patch].join(".");
}

export function isNewer(version: Version): boolean {
  const { major, minor, patch } = installedVersion;
  return (version.major - major || version.minor - minor || version.patch - patch) > 0;
}

export async function findNewer(signal: AbortSignal): Promise<Version | undefined> {
  try {
    const latest = await latestVersion(signal);
    return isNewer(latest) ? latest : undefined;
  } catch (error) {
    if (error instanceof Failure || error instanceof Cancelled) return undefined;
    throw error;
  }
}

export async function latestVersion(signal: AbortSignal): Promise<Version> {
  const target = (await fromGithub(redirectTarget(`${RELEASES}/latest`, signal))) ?? "";
  if (target === RELEASES) throw failure({ kind: "noReleases" });
  const prefix = `${RELEASES}/tag/`;
  const tag = target.startsWith(prefix) ? target.slice(prefix.length) : target;
  const version = tag.startsWith("v") ? parseVersion(tag.slice(1)) : undefined;
  if (version === undefined) throw failure({ kind: "unreadableRelease", tag });
  return version;
}

export async function replaceProgram(version: Version, interruption: Interruption): Promise<void> {
  const checksum = await downloadFile(version, CHECKSUM, interruption);
  const compressed = await downloadFile(version, COMPRESSED, interruption);
  const program = decompress(compressed);
  const [expected] = Buffer.from(checksum).toString("utf8").trim().split(/\s+/);
  if (createHash("sha256").update(program).digest("hex") !== expected) {
    throw failure({ kind: "corruptDownload" });
  }
  const path = process.execPath;
  try {
    await writeProgram(realpathSync(path), program, interruption);
  } catch (cause) {
    if (cause instanceof Cancelled) throw cause;
    throw failure({ kind: "cannotReplace", path, cause });
  }
}

async function downloadFile(
  version: Version,
  file: string,
  interruption: Interruption,
): Promise<Uint8Array> {
  const url: GithubUrl = `${RELEASES}/download/v${formatVersion(version)}/${file}`;
  const contents = await fromGithub(download(url, interruption.signal), version);
  await interruption.checkpoint();
  return contents;
}

async function fromGithub<T>(answer: Promise<T>, version?: Version): Promise<T> {
  try {
    return await answer;
  } catch (error) {
    if (!(error instanceof GithubError)) throw error;
    const { problem } = error;
    if (version !== undefined && problem.kind === "rejected" && problem.status === 404) {
      throw failure({ kind: "incompleteRelease", version });
    }
    throw failure({ kind: "github", problem });
  }
}

function decompress(compressed: Uint8Array): Uint8Array {
  try {
    return gunzipSync(compressed, { maxOutputLength: MAX_PROGRAM_BYTES });
  } catch {
    throw failure({ kind: "corruptDownload" });
  }
}

async function writeProgram(
  path: string,
  contents: Uint8Array,
  interruption: Interruption,
): Promise<void> {
  const { mode } = statSync(path);
  const prepared = join(dirname(path), `.dper-stack-${randomBytes(6).toString("hex")}`);
  const file = openSync(prepared, "wx", 0o600);
  try {
    try {
      writeFileSync(file, contents);
      fchmodSync(file, mode & 0o7777);
      fsyncSync(file);
    } finally {
      closeSync(file);
    }
    await interruption.checkpoint();
    renameSync(prepared, path);
  } finally {
    rmSync(prepared, { force: true });
  }
}

function failure(problem: UpdateProblem): Failure {
  return new Failure({ kind: "update", problem });
}

function readInstalledVersion(): Version {
  const version = parseVersion(manifest.version);
  if (version === undefined) throw new Error("package.json no declara MAYOR.MENOR.PARCHE");
  return version;
}
