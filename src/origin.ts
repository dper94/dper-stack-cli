import { AGENTS_FILE } from "./instructions.ts";
import type { SkillSelection } from "./cli.ts";
import { Failure, type OriginProblem } from "./failure.ts";
import { GithubError, download } from "./github.ts";
import { compareText } from "./ordering.ts";
import { DamagedArchive, readTarGz, type TarEntry } from "./tar.ts";

export const SKILLS_REPOSITORY = "dper94/dper-stack";

export type SkillName = string & { readonly __brand: "SkillName" };

export type SkillFile = { contents: Uint8Array; executable: boolean };

export type SkillFiles = ReadonlyMap<string, SkillFile>;

export type Content =
  { kind: "folder"; files: SkillFiles } | { kind: "instructions"; text: string };

export type Skill = { name: SkillName; content: Content };

export type Catalog = readonly Skill[];

export async function fetchCatalog(signal: AbortSignal): Promise<Catalog> {
  try {
    const url = `https://github.com/${SKILLS_REPOSITORY}/archive/HEAD.tar.gz` as const;
    return buildCatalog(readTarGz(await download(url, signal)));
  } catch (error) {
    if (error instanceof GithubError) throw failure({ kind: "github", problem: error.problem });
    if (error instanceof DamagedArchive) throw failure({ kind: "damaged", detail: error.message });
    throw error;
  }
}

export function skillNames(catalog: Catalog): SkillName[] {
  return catalog.map((skill) => skill.name);
}

export function selectSkills(catalog: Catalog, selection: SkillSelection): Catalog {
  if (selection.kind === "all") return catalog;
  const available = skillNames(catalog);
  const wanted = new Set(selection.names);
  const unknown = selection.names.filter((name) => !available.some((known) => known === name));
  if (unknown.length > 0) throw new Failure({ kind: "unknownSkills", unknown, available });
  return catalog.filter((skill) => wanted.has(skill.name));
}

type Folder = { files: Map<string, SkillFile>; unsupported: string | undefined };

function buildCatalog(entries: readonly TarEntry[]): Catalog {
  const folders = new Map<SkillName, Folder>();
  let instructions: string | undefined;
  for (const entry of entries) {
    const [, name, ...file] = splitPath(entry.path);
    if (name === AGENTS_FILE && file.length === 0) {
      instructions = readInstructions(entry);
      continue;
    }
    if (name === undefined || file.length === 0) continue;
    if (!isSkillName(name)) throw unsupported(entry.path);
    const folder = folders.get(name) ?? { files: new Map(), unsupported: undefined };
    folders.set(name, folder);
    if (entry.kind === "file") {
      const { contents, executable } = entry;
      folder.files.set(file.join("/"), { contents, executable });
    } else {
      folder.unsupported ??= entry.path;
    }
  }

  const skills: Skill[] = [];
  for (const [name, { files, unsupported: path }] of folders) {
    if (!files.has("SKILL.md")) continue;
    if (path !== undefined) throw unsupported(path);
    skills.push({ name, content: { kind: "folder", files } });
  }
  if (skills.length === 0) throw failure({ kind: "noSkills" });
  if (instructions !== undefined && isSkillName(AGENTS_FILE)) {
    skills.push({ name: AGENTS_FILE, content: { kind: "instructions", text: instructions } });
  }
  return skills.sort((a, b) => compareText(a.name, b.name));
}

function splitPath(path: string): string[] {
  const parts = path.split("/").filter((part) => part !== "");
  if (path.startsWith("/") || parts.includes("..") || parts.includes(".")) throw unsupported(path);
  return parts;
}

function isSkillName(name: string): name is SkillName {
  return !/\p{Cc}/u.test(name);
}

function readInstructions(entry: TarEntry): string {
  if (entry.kind !== "file") throw unsupported(entry.path);
  try {
    return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(entry.contents);
  } catch {
    throw unsupported(entry.path);
  }
}

function unsupported(path: string): Failure {
  return failure({ kind: "unsupportedContent", path });
}

function failure(problem: OriginProblem): Failure {
  return new Failure({ kind: "origin", problem });
}
