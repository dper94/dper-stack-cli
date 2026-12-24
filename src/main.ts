import { setTimeout } from "node:timers/promises";
import { isatty } from "node:tty";
import {
  ALL_SKILLS,
  parse,
  type Command,
  type InstallRequest,
  type SkillSelection,
  type SkillsRequest,
} from "./cli.ts";
import {
  chooseSkills,
  chooseToRemove,
  chooseToUpdate,
  chooseTools,
  confirmOperation,
  confirmReplacement,
} from "./questions.ts";
import { mainMenu, type MainChoice } from "./terminal/home.ts";
import { Cancelled, Failure } from "./failure.ts";
import { applyPlan, isSuccess } from "./install.ts";
import { listenForInterruption, type Interruption } from "./interruption.ts";
import {
  CANCELLED,
  CHECKING_VERSION,
  UP_TO_DATE,
  describeDownload,
  describeUpdated,
  describeUpdateNotice,
  describeOutdatedNotice,
  DONE,
  DOWNLOADING_SKILLS,
  NOTHING_INSTALLED,
  SKILLS_UP_TO_DATE,
  USAGE,
  VERSION,
  describeAffected,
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
import {
  addMissing,
  conflicts,
  countOutdated,
  currentProject,
  findInstalled,
  mayHaveSkills,
  rejectConflicts,
  planInstall,
  planRemove,
  planUpdate,
  selectInstalled,
  type Plan,
  type ProjectRoot,
} from "./project.ts";

import { findNewer, isNewer, latestVersion, replaceProgram } from "./update.ts";

const STDIN = 0;
const STDERR = 2;
const NOTICE_WAIT_MS = 1000;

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
    case "list":
      return await withUpdateNotice(() => runList(interruption));
    case "install":
      return await withUpdateNotice(() => runInstall(command.request, interruption));
    case "updateSkills":
      return await runUpdateSkills(command.request, interruption);
    case "remove":
      return await runRemove(command.request, interruption);
    case "update":
      return await runUpdate(interruption);
    case "menu":
      return await runMenu(interruption);
  }
}

async function withUpdateNotice(work: () => Promise<boolean>): Promise<boolean> {
  if (!canNotify()) return await work();
  const finished = new AbortController();
  const newer = findNewer(finished.signal);
  try {
    const completed = await work();
    if (completed) {
      const version = await Promise.race([newer, pause(NOTICE_WAIT_MS, finished.signal)]);
      if (version !== undefined) printError(describeUpdateNotice(version));
    }
    return completed;
  } finally {
    finished.abort();
    await newer;
  }
}

async function pause(milliseconds: number, signal: AbortSignal): Promise<undefined> {
  try {
    await setTimeout(milliseconds, undefined, { signal });
  } catch (error) {
    if (!signal.aborted) throw error;
  }
  return undefined;
}

async function runList(interruption: Interruption): Promise<boolean> {
  const catalog = await downloadCatalog(interruption);
  print(
    skillNames(catalog)
      .map((name) => `${name}\n`)
      .join(""),
  );
  if (canNotify()) showOutdatedNotice(catalog);
  return true;
}

function showOutdatedNotice(catalog: Catalog): void {
  try {
    const count = countOutdated(currentProject(), catalog);
    if (count > 0) printError(describeOutdatedNotice(count));
  } catch (error) {
    if (!(error instanceof Failure)) throw error;
  }
}

async function downloadCatalog(interruption: Interruption): Promise<Catalog> {
  printError(DOWNLOADING_SKILLS);
  const catalog = await fetchCatalog(interruption.signal);
  await interruption.checkpoint();
  return catalog;
}

async function runInstall(request: InstallRequest, interruption: Interruption): Promise<boolean> {
  return await installSkills(await downloadCatalog(interruption), request, interruption);
}

async function installSkills(
  catalog: Catalog,
  request: InstallRequest,
  interruption: Interruption,
): Promise<boolean> {
  const skills = selectSkills(catalog, request.skills);
  const root = currentProject();
  print(describeProject(root));
  let plan = planInstall(root, skills, request.tools);
  if (!request.withoutAsking && conflicts(plan).length > 0) {
    printError(describeConflicts(plan));
    if (!isInteractive()) throw new Failure({ kind: "needsConfirmation" });
    if (!(await confirmReplacement())) plan = rejectConflicts(plan);
  }
  return await carryOut(root, plan, "install", interruption);
}

async function runUpdate(interruption: Interruption): Promise<boolean> {
  printError(CHECKING_VERSION);
  const version = await latestVersion(interruption.signal);
  await interruption.checkpoint();
  if (!isNewer(version)) {
    print(UP_TO_DATE);
    return true;
  }
  printError(describeDownload(version));
  await replaceProgram(version, interruption);
  print(describeUpdated(version));
  return true;
}

async function runMenu(interruption: Interruption): Promise<boolean> {
  if (!isInteractive()) throw new Failure({ kind: "menuNeedsTerminal" });
  switch (await askMainChoice()) {
    case "exit":
      return true;
    case "update":
      return await runUpdate(interruption);
    case "updateSkills":
      return await runUpdateSkills(undefined, interruption);
    case "removeSkills":
      return await runRemove(undefined, interruption);
    case "installAll":
      return await installFromMenu(() => Promise.resolve(ALL_SKILLS), interruption);
    case "chooseSkills":
      return await installFromMenu(chooseSkills, interruption);
  }
}

async function askMainChoice(): Promise<MainChoice> {
  const finished = new AbortController();
  const { signal } = finished;
  try {
    const root = currentProject();
    return await mainMenu({
      newer: findNewer(signal),
      outdated: mayHaveSkills(root) ? findOutdated(root, signal) : undefined,
    });
  } finally {
    finished.abort();
  }
}

async function findOutdated(root: ProjectRoot, signal: AbortSignal): Promise<number> {
  try {
    return countOutdated(root, await fetchCatalog(signal));
  } catch (error) {
    if (error instanceof Failure || error instanceof Cancelled) return 0;
    throw error;
  }
}

async function installFromMenu(
  choose: (catalog: Catalog) => Promise<SkillSelection>,
  interruption: Interruption,
): Promise<boolean> {
  const catalog = await downloadCatalog(interruption);
  const skills = await choose(catalog);
  const request = { skills, tools: await chooseTools(), withoutAsking: false };
  return await installSkills(catalog, request, interruption);
}

async function runUpdateSkills(
  request: SkillsRequest | undefined,
  interruption: Interruption,
): Promise<boolean> {
  const catalog = await downloadCatalog(interruption);
  const root = currentProject();
  print(describeProject(root));
  const selection = request?.skills ?? ALL_SKILLS;
  const installed = findInstalled(root, catalog);
  if (installed.length === 0 && selection.kind === "all") {
    print(NOTHING_INSTALLED);
    return true;
  }
  const targets = selectInstalled(addMissing(root, installed, catalog), selection);
  let plan = planUpdate(root, targets);
  if (plan.length === 0) {
    print(SKILLS_UP_TO_DATE);
    return true;
  }
  if (request === undefined) plan = await chooseToUpdate(plan);
  if (request?.withoutAsking !== true) await confirm(plan, "update");
  return await carryOut(root, plan, "update", interruption);
}

async function runRemove(
  request: SkillsRequest | undefined,
  interruption: Interruption,
): Promise<boolean> {
  const catalog = await downloadCatalog(interruption);
  const root = currentProject();
  print(describeProject(root));
  const selection = request?.skills ?? ALL_SKILLS;
  const installed = findInstalled(root, catalog);
  if (installed.length === 0 && selection.kind === "all") {
    print(NOTHING_INSTALLED);
    return true;
  }
  const chosen = request === undefined ? await chooseToRemove(installed) : selection;
  const plan = planRemove(root, selectInstalled(installed, chosen));
  if (request?.withoutAsking !== true) await confirm(plan, "remove");
  return await carryOut(root, plan, "remove", interruption);
}

async function confirm(plan: Plan, operation: "update" | "remove"): Promise<void> {
  printError(describeAffected(plan, operation));
  if (!isInteractive()) throw new Failure({ kind: "needsConfirmation" });
  await confirmOperation(operation);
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

function canNotify(): boolean {
  return isatty(STDERR);
}

function isInteractive(): boolean {
  return isatty(STDIN) && isatty(STDERR);
}
