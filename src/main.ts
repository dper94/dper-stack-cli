import { parse, type Command } from "./cli.ts";
import { Cancelled, Failure } from "./failure.ts";
import { listenForInterruption, type Interruption } from "./interruption.ts";
import {
  CANCELLED,
  DOWNLOADING_SKILLS,
  USAGE,
  VERSION,
  explain,
  explainUnexpected,
} from "./messages.ts";
import { fetchCatalog, selectSkills, skillNames, type Catalog } from "./origin.ts";
import { print, printError } from "./output.ts";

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
      selectSkills(await downloadCatalog(interruption), command.request.skills);
      throw new Failure({ kind: "notMigrated" });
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
