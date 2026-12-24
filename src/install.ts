import { mkdirSync, mkdtempSync, readFileSync, rmSync, rmdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { renameAtomically } from "./atomic-rename.ts";
import { Cancelled } from "./failure.ts";
import { CLAUDE_IMPORT, merge } from "./instructions.ts";
import type { Interruption } from "./interruption.ts";
import type { SkillFiles } from "./origin.ts";
import {
  baseFolder,
  entryName,
  skillsFolder,
  stepLocation,
  type Destination,
  type Plan,
  type ProjectRoot,
  type Step,
} from "./project.ts";

export type Outcome =
  | { kind: "created" | "replaced" | "removed" | "unchanged" | "skipped" | "notAttempted" }
  | { kind: "failed"; cause: unknown };

export type StepResult = { name: string; destination: Destination; outcome: Outcome };

export type Report = { results: readonly StepResult[]; leftovers: readonly string[] };

export function isSuccess({ results }: Report): boolean {
  return !results.some(({ outcome }) => ["failed", "notAttempted"].includes(outcome.kind));
}

export async function applyPlan(
  root: ProjectRoot,
  plan: Plan,
  interruption: Interruption,
): Promise<Report> {
  const staging = new Staging(root);
  const outcomes = new Map<Step, Outcome>();
  try {
    if (await prepareAll(staging, plan, interruption, outcomes)) {
      await placeAll(staging, plan, interruption, outcomes);
    }
  } catch (error) {
    if (!(error instanceof Cancelled)) throw error;
  } finally {
    staging.clean();
  }
  const results = plan.map((step) => ({
    name: entryName(step.destination, step.skill.name),
    destination: step.destination,
    outcome: outcomes.get(step) ?? untouched(step),
  }));
  return { results, leftovers: staging.leftovers };
}

async function prepareAll(
  staging: Staging,
  plan: Plan,
  interruption: Interruption,
  outcomes: Map<Step, Outcome>,
): Promise<boolean> {
  for (const step of plan.filter(changesProject)) {
    try {
      await staging.prepare(step, interruption);
    } catch (cause) {
      if (cause instanceof Cancelled) throw cause;
      outcomes.set(step, { kind: "failed", cause });
      return false;
    }
  }
  return true;
}

async function placeAll(
  staging: Staging,
  plan: Plan,
  interruption: Interruption,
  outcomes: Map<Step, Outcome>,
): Promise<void> {
  for (const step of plan.filter(changesProject)) {
    await interruption.checkpoint();
    try {
      outcomes.set(step, staging.place(step));
    } catch (cause) {
      outcomes.set(step, { kind: "failed", cause });
    }
  }
}

function changesProject({ action }: Step): boolean {
  return action.kind !== "keep" && action.kind !== "skip";
}

function untouched({ action }: Step): Outcome {
  switch (action.kind) {
    case "keep":
      return { kind: "unchanged" };
    case "skip":
      return { kind: "skipped" };
    case "create":
    case "replace":
    case "remove":
      return { kind: "notAttempted" };
  }
}

class Staging {
  readonly leftovers: string[] = [];
  readonly #root: ProjectRoot;
  readonly #folders = new Map<Destination, string>();
  readonly #createdBases: string[] = [];

  constructor(root: ProjectRoot) {
    this.#root = root;
  }

  async prepare(step: Step, interruption: Interruption): Promise<void> {
    const prepared = this.#preparedPath(step);
    if (step.action.kind === "remove") return;
    const { content } = step.skill;
    if (content.kind === "folder") {
      await writeSkill(content.files, prepared, interruption);
    } else {
      writeFileSync(prepared, this.#instructionsFor(step, content.text));
    }
  }

  place(step: Step): Outcome {
    const prepared = this.#preparedPath(step);
    const installed = join(this.#root, stepLocation(step));
    if (step.action.kind === "remove") {
      renameAtomically(installed, prepared, "noReplace");
      return { kind: "removed" };
    }
    createFolder(join(this.#root, skillsFolder(step.destination)));
    if (step.action.kind === "replace") {
      renameAtomically(prepared, installed, "exchange");
      return { kind: "replaced" };
    }
    renameAtomically(prepared, installed, "noReplace");
    return { kind: "created" };
  }

  clean(): void {
    for (const folder of this.#folders.values()) {
      try {
        rmSync(folder, { recursive: true });
      } catch {
        this.leftovers.push(folder);
      }
    }
    for (const base of this.#createdBases) removeIfEmpty(base);
  }

  #preparedPath({ destination, skill }: Step): string {
    return join(this.#folder(destination), entryName(destination, skill.name));
  }

  #folder(destination: Destination): string {
    const existing = this.#folders.get(destination);
    if (existing !== undefined) return existing;
    const base = join(this.#root, baseFolder(destination));
    if (createFolder(base)) this.#createdBases.push(base);
    const folder = mkdtempSync(join(base, ".dper-stack-"));
    this.#folders.set(destination, folder);
    return folder;
  }

  #instructionsFor(step: Step, text: string): string {
    if (step.destination === "claudeFile") return CLAUDE_IMPORT;
    if (step.action.kind !== "replace" || step.action.foreign) return text;
    return merge(text, readFileSync(join(this.#root, stepLocation(step)), "utf8"));
  }
}

async function writeSkill(
  files: SkillFiles,
  folder: string,
  interruption: Interruption,
): Promise<void> {
  for (const [relative, { contents, executable }] of files) {
    await interruption.checkpoint();
    const path = join(folder, relative);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, contents, { flag: "wx", mode: executable ? 0o777 : 0o666 });
  }
}

function createFolder(path: string): boolean {
  try {
    mkdirSync(path);
    return true;
  } catch (error) {
    if (hasCode(error, "EEXIST")) return false;
    throw error;
  }
}

function removeIfEmpty(folder: string): void {
  try {
    rmdirSync(folder);
  } catch (error) {
    if (!hasCode(error, "ENOTEMPTY") && !hasCode(error, "EEXIST")) throw error;
  }
}

function hasCode(error: unknown, code: string): boolean {
  return error instanceof Error && "code" in error && error.code === code;
}
