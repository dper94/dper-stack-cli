import { isatty } from "node:tty";
import { parse, type Command, type InstallRequest } from "./cli.ts";
import { Cancelled, Failure } from "./failure.ts";
import { applyPlan, isSuccess } from "./install.ts";
import { listenForInterruption, type Interruption } from "./interruption.ts";
import {
  CANCELLED,
  DONE,
  DOWNLOADING_SKILLS,
  USAGE,
  VERSION,
  describeConflicts,
  describeIncomplete,
  describeLeftovers,
  describeProject,
  describeResults,
  explain,
  explainUnexpected,
  type Operation,
} from "./messages.ts";
import { fetchCatalog, selectSkills, skillNames, type Catalog } from "./origin.ts";
import { print, printError } from "./output.ts";
import { conflicts, currentProject, planInstall, type Plan, type ProjectRoot } from "./project.ts";

const STDIN = 0;
const STDERR = 2;

process.exitCode = await main();

async function main(): Promise<number> {
  try {
    const command = parse(process.argv.slice(2));
    return (await run(command, listenForInterruption())) ? 0 : 1;
  } catch (error) {
    if (error instanceof Cancelled) {
      printError(CANCELLED);
      return 0;
    }
    const reason = error instanceof Failure ? explain(error.problem) : explainUnexpected(error);
    printError(`Error: ${reason}\n`);
    return 1;
  }
}

async function run(command: Command, interruption: Interruption): Promise<boolean> {
  switch (command.kind) {
    case "help":
      print(USAGE);
      return true;
    case "version":
      print(VERSION);
      return true;
    case "list": {
      const catalog = await downloadCatalog(interruption);
      print(
        skillNames(catalog)
          .map((name) => `${name}\n`)
          .join(""),
      );
      return true;
    }
    case "install":
      return await runInstall(command.request, interruption);
    case "menu":
    case "update":
    case "updateSkills":
    case "remove":
      throw new Failure({ kind: "notMigrated" });
  }
}

async function downloadCatalog(interruption: Interruption): Promise<Catalog> {
  printError(DOWNLOADING_SKILLS);
  const catalog = await fetchCatalog(interruption.signal);
  await interruption.checkpoint();
  return catalog;
}

async function runInstall(request: InstallRequest, interruption: Interruption): Promise<boolean> {
  const skills = selectSkills(await downloadCatalog(interruption), request.skills);
  const root = currentProject();
  print(describeProject(root));
  const plan = planInstall(root, skills, request.tools);
  if (!request.withoutAsking && conflicts(plan).length > 0) {
    if (isInteractive()) throw new Failure({ kind: "notMigrated" });
    printError(describeConflicts(plan));
    throw new Failure({ kind: "needsConfirmation" });
  }
  return await carryOut(root, plan, "install", interruption);
}

async function carryOut(
  root: ProjectRoot,
  plan: Plan,
  operation: Operation,
  interruption: Interruption,
): Promise<boolean> {
  await interruption.checkpoint();
  const report = await applyPlan(root, plan, interruption);
  print(describeResults(report, operation));
  printError(describeLeftovers(report));
  const completed = isSuccess(report);
  if (completed) print(DONE);
  else printError(describeIncomplete(operation));
  return completed;
}

function isInteractive(): boolean {
  return isatty(STDIN) && isatty(STDERR);
}
