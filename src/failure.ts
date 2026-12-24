import type { UsageProblem } from "./cli.ts";
import type { GithubProblem } from "./github.ts";
import type { SkillName } from "./origin.ts";
import type { Version } from "./update.ts";

export type OriginProblem =
  | { kind: "github"; problem: GithubProblem }
  | { kind: "damaged"; detail: string }
  | { kind: "unsupportedContent"; path: string }
  | { kind: "noSkills" };

export type UpdateProblem =
  | { kind: "github"; problem: GithubProblem }
  | { kind: "noReleases" }
  | { kind: "incompleteRelease"; version: Version }
  | { kind: "unreadableRelease"; tag: string }
  | { kind: "corruptDownload" }
  | { kind: "cannotReplace"; path: string; cause: unknown };

export type ProjectProblem =
  | { kind: "unsafeFolder"; path: string }
  | { kind: "unsafeFile"; path: string }
  | { kind: "unreadable"; path: string; cause: unknown };

export type Problem =
  | { kind: "usage"; problem: UsageProblem }
  | { kind: "unknownSkills"; unknown: string[]; available: SkillName[] }
  | { kind: "notInstalled"; names: string[]; installed: SkillName[] }
  | { kind: "origin"; problem: OriginProblem }
  | { kind: "project"; problem: ProjectProblem }
  | { kind: "update"; problem: UpdateProblem }
  | { kind: "menuNeedsTerminal" }
  | { kind: "needsConfirmation" }
  | { kind: "currentFolder"; cause: unknown }
  | { kind: "terminalClosed" }
  | { kind: "notMigrated" };

export class Failure extends Error {
  readonly problem: Problem;

  constructor(problem: Problem) {
    super(problem.kind);
    this.problem = problem;
  }
}

export class Cancelled extends Error {}
