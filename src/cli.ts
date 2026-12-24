import { Failure } from "./failure.ts";
import { TOOLS, isTool, type Tool, type ToolSet } from "./project.ts";
import { compareText } from "./ordering.ts";

export type SkillSelection = { kind: "all" } | { kind: "named"; names: string[] };

export type SkillsRequest = { skills: SkillSelection; withoutAsking: boolean };

export type InstallRequest = SkillsRequest & { tools: ToolSet };

export type Command =
  | { kind: "menu" }
  | { kind: "help" }
  | { kind: "version" }
  | { kind: "list" }
  | { kind: "update" }
  | { kind: "updateSkills"; request: SkillsRequest }
  | { kind: "install"; request: InstallRequest }
  | { kind: "remove"; request: SkillsRequest };

export type UsageProblem =
  | { kind: "unknownCommand"; name: string }
  | { kind: "unknownOption"; option: string }
  | { kind: "unexpectedArgument"; value: string }
  | { kind: "unexpectedValue"; option: string }
  | { kind: "missingSelection" }
  | { kind: "namesWithAll" }
  | { kind: "missingSkillsOption" }
  | { kind: "missingTools" }
  | { kind: "unknownTools"; ids: string[] };

export const ALL_SKILLS: SkillSelection = { kind: "all" };

export function namedSkills(names: Iterable<string>): SkillSelection {
  return { kind: "named", names: [...new Set(names)].sort(compareText) };
}

export function parse(args: readonly string[]): Command {
  const reader = new ArgumentReader(args);
  const first = reader.next();
  if (first === undefined) return { kind: "menu" };
  if (first.kind === "option") {
    if (isHelp(first)) return { kind: "help" };
    if (first.name === "--version" || first.name === "-V") return { kind: "version" };
    throw unknownOption(first);
  }
  switch (first.value) {
    case "list":
      return parseList(reader);
    case "update":
      return parseUpdate(reader);
    case "install":
      return parseInstall(reader);
    case "remove":
      return parseRemove(reader);
    default:
      throw misuse({ kind: "unknownCommand", name: first.value });
  }
}

type Option = { kind: "option"; name: string; value: string | undefined };
type Argument = Option | { kind: "value"; value: string };

class ArgumentReader {
  readonly #args: readonly string[];
  #position = 0;
  #onlyValues = false;

  constructor(args: readonly string[]) {
    this.#args = args;
  }

  next(): Argument | undefined {
    const arg = this.nextRaw();
    if (arg === undefined) return undefined;
    if (this.#onlyValues || arg === "-" || !arg.startsWith("-"))
      return { kind: "value", value: arg };
    if (arg === "--") {
      this.#onlyValues = true;
      return this.next();
    }
    if (!arg.startsWith("--")) {
      const letter = String.fromCodePoint(arg.codePointAt(1) ?? 0);
      return { kind: "option", name: `-${letter}`, value: undefined };
    }
    const equals = arg.indexOf("=");
    if (equals === -1) return { kind: "option", name: arg, value: undefined };
    return { kind: "option", name: arg.slice(0, equals), value: arg.slice(equals + 1) };
  }

  nextRaw(): string | undefined {
    return this.#args[this.#position++];
  }
}

function parseList(reader: ArgumentReader): Command {
  const arg = reader.next();
  if (arg === undefined) return { kind: "list" };
  if (arg.kind === "value") throw misuse({ kind: "unexpectedArgument", value: arg.value });
  if (isHelp(arg)) return { kind: "help" };
  throw unknownOption(arg);
}

function parseUpdate(reader: ArgumentReader): Command {
  const flags = readFlags(reader, ["--skills", "--yes"]);
  if (flags === "help") return { kind: "help" };
  const withoutAsking = flags.given.has("--yes");
  if (!flags.given.has("--skills")) {
    if (withoutAsking || flags.names.length > 0) throw misuse({ kind: "missingSkillsOption" });
    return { kind: "update" };
  }
  const skills = flags.names.length === 0 ? ALL_SKILLS : namedSkills(flags.names);
  return { kind: "updateSkills", request: { skills, withoutAsking } };
}

function parseRemove(reader: ArgumentReader): Command {
  const flags = readFlags(reader, ["--all", "--yes"]);
  if (flags === "help") return { kind: "help" };
  return {
    kind: "remove",
    request: { skills: explicitSelection(flags), withoutAsking: flags.given.has("--yes") },
  };
}

function parseInstall(reader: ArgumentReader): Command {
  let toolList: string | undefined;
  const flags = readFlags(reader, ["--all", "--yes"], (option) => {
    if (option.name !== "--tools") return false;
    const value = option.value ?? reader.nextRaw();
    if (value === undefined) throw misuse({ kind: "missingTools" });
    toolList = `${toolList ?? ""},${value}`;
    return true;
  });
  if (flags === "help") return { kind: "help" };
  return {
    kind: "install",
    request: {
      skills: explicitSelection(flags),
      tools: toolList === undefined ? TOOLS : parseTools(toolList),
      withoutAsking: flags.given.has("--yes"),
    },
  };
}

type Flags = { given: ReadonlySet<string>; names: string[] };

function readFlags(
  reader: ArgumentReader,
  known: readonly string[],
  readOther: (option: Option) => boolean = () => false,
): Flags | "help" {
  const given = new Set<string>();
  const names: string[] = [];
  for (let arg = reader.next(); arg !== undefined; arg = reader.next()) {
    if (arg.kind === "value") {
      names.push(arg.value);
    } else if (known.includes(arg.name)) {
      if (arg.value !== undefined) throw misuse({ kind: "unexpectedValue", option: arg.name });
      given.add(arg.name);
    } else if (isHelp(arg)) {
      return "help";
    } else if (!readOther(arg)) {
      throw unknownOption(arg);
    }
  }
  return { given, names };
}

function explicitSelection({ given, names }: Flags): SkillSelection {
  const all = given.has("--all");
  if (all && names.length > 0) throw misuse({ kind: "namesWithAll" });
  if (all) return ALL_SKILLS;
  if (names.length === 0) throw misuse({ kind: "missingSelection" });
  return namedSkills(names);
}

function parseTools(list: string): ToolSet {
  const ids = list
    .split(",")
    .map((id) => id.trim())
    .filter((id) => id !== "");
  const unknown = ids.filter((id) => !isTool(id));
  if (unknown.length > 0) throw misuse({ kind: "unknownTools", ids: unknown });
  const [first, ...rest]: Tool[] = ids.filter(isTool);
  if (first === undefined) throw misuse({ kind: "missingTools" });
  return [first, ...rest];
}

function isHelp(option: Option): boolean {
  return option.name === "--help" || option.name === "-h";
}

function unknownOption(option: Option): Failure {
  return misuse({ kind: "unknownOption", option: option.name });
}

function misuse(problem: UsageProblem): Failure {
  return new Failure({ kind: "usage", problem });
}
