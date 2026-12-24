import { expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { Origin } from "./support/origin.ts";
import { FOLDERS, SKILLS_URL, Sandbox, readFiles } from "./support/sandbox.ts";

const OLD = "versión anterior\n";
const NEW = "versión nueva\n";
const FIRST = ".claude/skills/skill-0000/SKILL.md";

type Scenario = {
  args: readonly string[];
  skills: number;
  documents: number;
  delays: readonly number[];
  hasStarted: (sandbox: Sandbox) => boolean;
  expected: "nothing" | "halfway";
};

const isStaging = (sandbox: Sandbox): boolean =>
  sandbox.names(".claude").some((name) => name.startsWith(".dper-stack-"));

function isPlacing(sandbox: Sandbox): boolean {
  try {
    return readFileSync(sandbox.path(FIRST), "utf8") === NEW;
  } catch (error) {
    if (error instanceof Error && "code" in error && error.code === "ENOENT") return true;
    throw error;
  }
}

const PLACING = {
  skills: 1500,
  documents: 1,
  delays: [0, 0, 1, 2, 4],
  hasStarted: isPlacing,
  expected: "halfway",
} as const;

const SCENARIOS: [string, Scenario][] = [
  [
    "al preparar",
    {
      args: ["install", "--all", "--yes"],
      skills: 12,
      documents: 60,
      delays: [0, 1, 2, 3, 5],
      hasStarted: isStaging,
      expected: "nothing",
    },
  ],
  ["al colocar", { args: ["install", "--all", "--yes"], ...PLACING }],
  ["al actualizar", { args: ["update", "--skills", "--yes"], ...PLACING }],
  ["al eliminar", { args: ["remove", "--all", "--yes"], ...PLACING }],
];

function skillName(index: number): string {
  return `skill-${String(index).padStart(4, "0")}`;
}

function buildOrigin({ skills, documents }: Scenario, text: string): Origin {
  const files = new Map<string, string>();
  for (let skill = 0; skill < skills; skill++) {
    files.set(`${skillName(skill)}/SKILL.md`, text);
    for (let index = 0; index < documents; index++) {
      files.set(`${skillName(skill)}/docs/${String(index)}.md`, text);
    }
  }
  return Origin.of(files);
}

function countChanged(sandbox: Sandbox, scenario: Scenario): number {
  let changed = 0;
  for (const folder of FOLDERS) {
    for (let skill = 0; skill < scenario.skills; skill++) {
      const path = join(sandbox.path(folder), skillName(skill));
      if (!existsSync(path)) {
        if (scenario.args[0] !== "remove") throw new Error(`falta ${path}`);
        changed++;
        continue;
      }
      const files = readFiles(path);
      const versions = new Set(files.values());
      if (files.size !== scenario.documents + 1 || versions.size !== 1) {
        throw new Error(`${path} quedó a medias`);
      }
      if (versions.has(NEW)) changed++;
    }
  }
  return changed;
}

for (const [name, scenario] of SCENARIOS) {
  test.each(["SIGINT", "SIGKILL"] as const)(
    `${name}, %s deja cada skill completa`,
    async (signal) => {
      const total = scenario.skills * FOLDERS.length;
      const [old, newer] = [buildOrigin(scenario, OLD), buildOrigin(scenario, NEW)];
      const history: number[] = [];
      for (const delay of scenario.delays) {
        using sandbox = await Sandbox.create("T-06", old);
        expect((await sandbox.run(["install", "--all"])).code).toBe(0);
        sandbox.setOrigin(newer);

        const child = sandbox.spawn(scenario.args);
        const output = Promise.all([child.stdout.text(), child.stderr.text()]);
        while (!scenario.hasStarted(sandbox) && child.exitCode === null) await Bun.sleep(0);
        await Bun.sleep(delay);
        child.kill(signal);
        await child.exited;
        const [stdout] = await output;

        const changed = countChanged(sandbox, scenario);
        history.push(changed);
        sandbox.record(
          `${name}, ${signal} a los ${String(delay)} ms: ${String(changed)} de ${String(total)}`,
        );
        if (child.exitCode !== null) {
          expect(child.exitCode).toBe(changed === total ? 0 : 1);
          sandbox.expectNoStaging();
          expect(stdout.match(/pendiente |no instalada /g)?.length ?? 0).toBe(total - changed);
        }
        if (signal === "SIGINT") expect(child.exitCode).not.toBeNull();
      }
      const reached = history.some((changed) =>
        scenario.expected === "nothing" ? changed === 0 : changed > 0 && changed < total,
      );
      expect({ history, reached }).toEqual({ history, reached: true });
    },
  );
}

test("Ctrl+C durante la descarga cancela sin cambiar nada", async () => {
  using sandbox = await Sandbox.create("T-06", Origin.sample());
  expect((await sandbox.run(["install", "--all"])).code).toBe(0);
  const before = sandbox.snapshot();
  sandbox.setAnswer(SKILLS_URL, { kind: "hang" });
  for (const args of [
    ["list"],
    ["install", "--all"],
    ["update", "--skills", "--yes"],
    ["remove", "--all", "--yes"],
  ]) {
    const requests = sandbox.github.requests.length;
    const child = sandbox.spawn(args);
    const output = Promise.all([child.stdout.text(), child.stderr.text()]);
    while (sandbox.github.requests.length === requests) await Bun.sleep(1);
    child.kill("SIGINT");
    expect(await child.exited).toBe(0);
    expect(await output).toEqual([
      "",
      "Descargando las skills de dper94/dper-stack...\nCancelado. No se ha cambiado nada.\n",
    ]);
    expect(sandbox.snapshot()).toEqual(before);
  }
});
