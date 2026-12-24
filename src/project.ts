import { existsSync, lstatSync, readFileSync, readdirSync, type Stats } from "node:fs";
import { dirname, join } from "node:path";
import { Failure, type ProjectProblem } from "./failure.ts";
import { AGENTS_FILE, CLAUDE_FILE, CLAUDE_IMPORT, haveSameRules, isOwn } from "./instructions.ts";
import type { Catalog, Skill, SkillFiles, SkillName } from "./origin.ts";

export const TOOLS = ["claude", "codex", "antigravity", "opencode"] as const;

export type Tool = (typeof TOOLS)[number];

export type ToolSet = readonly [Tool, ...Tool[]];

const DESTINATIONS = ["claude", "agents", "agentsFile", "claudeFile"] as const;

export type Destination = (typeof DESTINATIONS)[number];

type SkillsDestination = "claude" | "agents";

export type Action =
  | { kind: "create" }
  | { kind: "replace"; foreign: boolean }
  | { kind: "keep" }
  | { kind: "skip" }
  | { kind: "remove"; differs: boolean };

export type Step = { skill: Skill; destination: Destination; action: Action };

export type Plan = readonly Step[];

export type ProjectRoot = string & { readonly __brand: "ProjectRoot" };

export function isTool(id: string): id is Tool {
  return TOOLS.some((tool) => tool === id);
}

export function toolDestination(tool: Tool): SkillsDestination {
  return tool === "claude" ? "claude" : "agents";
}

export function baseFolder(destination: Destination): string {
  switch (destination) {
    case "claude":
      return ".claude";
    case "agents":
      return ".agents";
    case "agentsFile":
    case "claudeFile":
      return "";
  }
}

export function skillsFolder(destination: Destination): string {
  const base = baseFolder(destination);
  return base === "" ? "" : `${base}/skills`;
}

export function entryName(destination: Destination, skill: SkillName): string {
  switch (destination) {
    case "claude":
    case "agents":
      return skill;
    case "agentsFile":
      return AGENTS_FILE;
    case "claudeFile":
      return CLAUDE_FILE;
  }
}

export function stepLocation({ skill, destination }: Pick<Step, "skill" | "destination">): string {
  return join(skillsFolder(destination), entryName(destination, skill.name));
}

export function currentProject(): ProjectRoot {
  const current = currentFolder();
  for (let folder = current; ; folder = dirname(folder)) {
    if (existsSync(join(folder, ".git"))) return asRoot(folder);
    if (folder === dirname(folder)) return asRoot(current);
  }
}

export function planInstall(root: ProjectRoot, skills: Catalog, tools: ToolSet): Plan {
  const forSkills = new Set<Destination>(tools.map(toolDestination));
  const forInstructions = instructionsDestinations(root, forSkills.has("claude"));
  return DESTINATIONS.flatMap((destination) =>
    skills
      .filter(({ content }) =>
        (content.kind === "folder" ? forSkills : forInstructions).has(destination),
      )
      .map((skill) => ({
        skill,
        destination,
        action: installAction(inspect(root, skill, destination)),
      })),
  );
}

export function conflicts(plan: Plan): Plan {
  return plan.filter((step) => step.action.kind === "replace");
}

type Copy = "missing" | "identical" | "described" | "different" | "foreign";

function installAction(copy: Copy): Action {
  switch (copy) {
    case "missing":
      return { kind: "create" };
    case "identical":
    case "described":
      return { kind: "keep" };
    case "different":
    case "foreign":
      return { kind: "replace", foreign: copy === "foreign" };
  }
}

function inspect(root: ProjectRoot, skill: Skill, destination: Destination): Copy {
  const path = join(root, stepLocation({ skill, destination }));
  if (skill.content.kind === "folder") {
    if (!hasSkillsFolder(root, destination) || !isRealFolder(path)) return "missing";
    return isIdentical(skill.content.files, path) ? "identical" : "different";
  }
  const expected = destination === "claudeFile" ? CLAUDE_IMPORT : skill.content.text;
  const data = inspectPath(path);
  if (data === undefined) return "missing";
  if (!data.isFile()) throw failure({ kind: "unsafeFile", path });
  const contents = readFile(path);
  if (contents.equals(Buffer.from(expected))) return "identical";
  const installed = decode(contents);
  if (installed === undefined || !isOwn(installed)) return "foreign";
  return haveSameRules(expected, installed) ? "described" : "different";
}

function instructionsDestinations(
  root: ProjectRoot,
  usesClaude: boolean,
): ReadonlySet<Destination> {
  const hasClaudeFile = [CLAUDE_FILE, `.claude/${CLAUDE_FILE}`].some((file) =>
    entryExists(join(root, file)),
  );
  return new Set(usesClaude && !hasClaudeFile ? ["agentsFile", "claudeFile"] : ["agentsFile"]);
}

function hasSkillsFolder(root: ProjectRoot, destination: Destination): boolean {
  return (
    isRealFolder(join(root, baseFolder(destination))) &&
    isRealFolder(join(root, skillsFolder(destination)))
  );
}

function isRealFolder(path: string): boolean {
  const data = inspectPath(path);
  if (data === undefined) return false;
  if (!data.isDirectory()) throw failure({ kind: "unsafeFolder", path });
  return true;
}

function isIdentical(files: SkillFiles, installed: string): boolean {
  let matching = 0;
  const pending = [""];
  for (let folder = pending.pop(); folder !== undefined; folder = pending.pop()) {
    const folderPath = join(installed, folder);
    for (const entry of reading(folderPath, () =>
      readdirSync(folderPath, { withFileTypes: true }),
    )) {
      const relative = join(folder, entry.name);
      if (entry.isDirectory()) {
        pending.push(relative);
        continue;
      }
      const expected = entry.isFile() ? files.get(relative) : undefined;
      if (expected === undefined) return false;
      if (!readFile(join(installed, relative)).equals(expected.contents)) return false;
      matching++;
    }
  }
  return matching === files.size;
}

function currentFolder(): string {
  try {
    return process.cwd();
  } catch (cause) {
    throw new Failure({ kind: "currentFolder", cause });
  }
}

function asRoot(folder: string): ProjectRoot {
  if (!isProjectRoot(folder)) throw new Error(`la carpeta «${folder}» no es una ruta absoluta`);
  return folder;
}

function isProjectRoot(folder: string): folder is ProjectRoot {
  return folder.startsWith("/");
}

function inspectPath(path: string): Stats | undefined {
  return reading(path, () => {
    try {
      return lstatSync(path);
    } catch (error) {
      if (isMissing(error)) return undefined;
      throw error;
    }
  });
}

function entryExists(path: string): boolean {
  try {
    lstatSync(path);
    return true;
  } catch {
    return false;
  }
}

function readFile(path: string): Buffer {
  return reading(path, () => readFileSync(path));
}

function reading<T>(path: string, read: () => T): T {
  try {
    return read();
  } catch (cause) {
    throw failure({ kind: "unreadable", path, cause });
  }
}

function isMissing(error: unknown): boolean {
  return error instanceof Error && "code" in error && error.code === "ENOENT";
}

function decode(contents: Uint8Array): string | undefined {
  try {
    return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(contents);
  } catch {
    return undefined;
  }
}

function failure(problem: ProjectProblem): Failure {
  return new Failure({ kind: "project", problem });
}
