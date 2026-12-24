import { expect, test } from "bun:test";
import { mkdirSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import { Origin } from "./support/origin.ts";
import { AGENTS, CLAUDE, FOLDERS, Sandbox } from "./support/sandbox.ts";

const ALL = ["alfa", "media", "zeta"];

test.each([true, false])("install --all instala en el proyecto (con git: %p)", async (withGit) => {
  const origin = Origin.sample();
  using sandbox = await Sandbox.create("T-02", origin);
  const nested = sandbox.path("src/nested");
  mkdirSync(nested, { recursive: true });
  if (withGit) mkdirSync(sandbox.path(".git"));
  const [root, prefix] = withGit ? [sandbox.project, ""] : [nested, "src/nested/"];

  const run = await sandbox.run(["install", "--all"], { cwd: nested });

  const names = ALL.map((name) => `  nueva         ${name}\n`).join("");
  expect(run).toEqual({
    code: 0,
    stdout: `Proyecto: ${root}\n\n${CLAUDE}\n${names}\n${AGENTS}\n${names}\nListo.\n`,
    stderr: "Descargando las skills de dper94/dper-stack...\n",
  });
  for (const folder of FOLDERS) {
    const installed = `${prefix}${folder}`;
    expect(sandbox.names(installed)).toEqual(ALL);
    for (const name of ALL) sandbox.expectInstalled(installed, name, origin);
    const mode = (file: string): number => statSync(join(sandbox.path(installed), file)).mode;
    expect(mode("media/scripts/run.sh") & 0o100).not.toBe(0);
    expect(mode("media/SKILL.md") & 0o111).toBe(0);
    expect(sandbox.names(installed.replace("/skills", ""))).toEqual(["skills"]);
  }
  expect(sandbox.exists(CLAUDE)).toBe(withGit);
});

test("instala solo las skills y herramientas elegidas", async () => {
  const origin = Origin.sample();
  const cases: [string[], string[], string[]][] = [
    [["zeta"], ["zeta"], ["zeta"]],
    [
      ["zeta", "alfa"],
      ["alfa", "zeta"],
      ["alfa", "zeta"],
    ],
    [["alfa", "--tools", "opencode"], [], ["alfa"]],
    [["alfa", "--tools", "claude"], ["alfa"], []],
    [["--all", "--tools=codex,antigravity,opencode"], [], ALL],
  ];
  for (const [args, claude, agents] of cases) {
    using sandbox = await Sandbox.create("T-02", origin);
    const run = await sandbox.run(["install", ...args]);
    expect(run.code).toBe(0);
    for (const [folder, expected] of [
      [CLAUDE, claude],
      [AGENTS, agents],
    ] as const) {
      expect(sandbox.names(folder)).toEqual(expected);
      for (const name of expected) sandbox.expectInstalled(folder, name, origin);
    }
    expect(sandbox.exists(".claude")).toBe(claude.length > 0);
    expect(sandbox.exists(".agents")).toBe(agents.length > 0);
    expect(run.stdout.match(/nueva /g)).toHaveLength(claude.length + agents.length);
  }
});

test("reinstalar respeta lo igual y pide --yes para lo distinto", async () => {
  const origin = Origin.sample();
  using sandbox = await Sandbox.create("T-02", origin);
  expect((await sandbox.run(["install", "--all"])).code).toBe(0);

  sandbox.write(".claude/skills/alfa/SKILL.md", "mi edición");
  sandbox.write(".claude/skills/alfa/extra/sobra.md", "sobra");
  rmSync(sandbox.path(".agents/skills/media/SKILL.md"));
  sandbox.write(".claude/skills/propia/SKILL.md", "ajena al origen");
  const before = sandbox.snapshot();

  const refused = await sandbox.run(["install", "--all"]);
  expect(refused.code).toBe(1);
  expect(refused.stderr).toEndWith(
    "Estas skills ya existen en el proyecto y son distintas a las del repositorio:\n" +
      "  .claude/skills/alfa\n  .agents/skills/media\n" +
      "Error: no se ha cambiado nada. Usa --yes para continuar sin preguntar.\n",
  );
  expect(sandbox.snapshot()).toEqual(before);

  const replaced = await sandbox.run(["install", "--all", "--yes"]);
  expect(replaced.code).toBe(0);
  expect(replaced.stdout.match(/reemplazada /g)).toHaveLength(2);
  expect(replaced.stdout.match(/sin cambios /g)).toHaveLength(4);
  for (const folder of FOLDERS) {
    for (const name of ALL) sandbox.expectInstalled(folder, name, origin);
  }
  sandbox.expectNoStaging();

  const after = sandbox.snapshot();
  for (const skill of [
    ".claude/skills/propia",
    ".claude/skills/zeta",
    ".claude/skills/media",
    ".agents/skills/alfa",
  ]) {
    const pick = (state: Map<string, string>): [string, string][] =>
      [...state].filter(([path]) => `${path}/`.startsWith(`${skill}/`));
    expect(pick(before).length).toBeGreaterThan(1);
    expect(pick(after)).toEqual(pick(before));
  }

  const again = await sandbox.run(["install", "--all"]);
  expect(again.code).toBe(0);
  expect(again.stdout.match(/sin cambios /g)).toHaveLength(6);
  expect(sandbox.snapshot()).toEqual(after);
});

test("escribe el informe completo aunque la salida se lea despacio", async () => {
  const count = 3000;
  const files: [string, { contents: string; executable: boolean }][] = Array.from(
    { length: count },
    (_, index) => [`skill-${String(index)}/SKILL.md`, { contents: "# Una\n", executable: false }],
  );
  using sandbox = await Sandbox.create("T-02", new Origin(files));
  const child = sandbox.spawn(["install", "--all"]);
  await Bun.sleep(1500);
  const [stdout, stderr] = await Promise.all([child.stdout.text(), child.stderr.text()]);
  expect(await child.exited).toBe(0);
  expect(stdout.match(/ nueva /g)).toHaveLength(count * 2);
  expect(stdout).toEndWith("\nListo.\n");
  expect(stderr).not.toContain("Error");
});
