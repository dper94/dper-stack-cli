import { expect, test } from "bun:test";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { Origin } from "../support/origin.ts";
import { AGENTS, CLAUDE, FOLDERS, Sandbox, readFiles } from "../support/sandbox.ts";
import { KEYS, type Terminal } from "../support/terminal.ts";

const DOWNLOAD =
  "curl -fsSL https://github.com/dper94/dper-stack/archive/HEAD.tar.gz | tar xz --strip-components=1";

async function realSandbox(): Promise<{ sandbox: Sandbox; expected: string; skills: string[] }> {
  const sandbox = await Sandbox.create("T-20", new Origin());
  sandbox.useRealNetwork();
  const expected = join(sandbox.root, "esperado");
  mkdirSync(expected);
  expect(Bun.spawnSync(["sh", "-c", DOWNLOAD], { cwd: expected }).success).toBe(true);
  const skills = readdirSync(expected)
    .filter((name) => existsSync(join(expected, name, "SKILL.md")))
    .sort();
  expect(skills.length).toBeGreaterThanOrEqual(2);
  return { sandbox, expected, skills };
}

async function installAllFromMenu(sandbox: Sandbox): Promise<Terminal> {
  const terminal = sandbox.terminal([]);
  await terminal.waitFor("Enter elegir");
  await terminal.choose("Instalar todas");
  await terminal.acceptAllTools();
  return terminal;
}

test.concurrent("instala, conserva y reemplaza las skills publicadas", async () => {
  const { sandbox, expected, skills } = await realSandbox();
  using _ = sandbox;
  const expectCurrent = (folder: string, name: string): void => {
    expect(readFiles(join(sandbox.path(folder), name))).toEqual(readFiles(join(expected, name)));
  };
  const [edited = "", deleted = ""] = skills;

  using first = await installAllFromMenu(sandbox);
  expect((await first.finish()).code).toBe(0);
  for (const folder of FOLDERS) {
    expect(sandbox.names(folder)).toEqual(skills);
    for (const name of skills) expectCurrent(folder, name);
  }

  sandbox.write(`${CLAUDE}/${edited}/SKILL.md`, "mi edición");
  rmSync(join(sandbox.path(CLAUDE), deleted), { recursive: true });
  using second = await installAllFromMenu(sandbox);
  await second.waitUntil(
    "la pregunta",
    (screen) => screen.includes("¿Qué hago con ellas?") && screen.includes("Conservar las mías"),
  );
  await second.choose("Conservar las mías");
  expect((await second.finish()).code).toBe(0);
  expect(readFileSync(sandbox.path(`${CLAUDE}/${edited}/SKILL.md`), "utf8")).toBe("mi edición");
  expectCurrent(CLAUDE, deleted);

  const replaced = await sandbox.run(["install", "--all", "--yes"]);
  expect(replaced.code).toBe(0);
  expect(replaced.stdout.match(/reemplazada /g)).toHaveLength(1);
  expectCurrent(CLAUDE, edited);
  const again = await sandbox.run(["install", "--all"]);
  expect(again.code).toBe(0);
  const instructions = existsSync(join(expected, "AGENTS.md")) ? 1 : 0;
  expect(again.stdout.match(/sin cambios /g)).toHaveLength(skills.length * 2 + instructions);

  const other = join(sandbox.root, "otro");
  mkdirSync(other);
  const started = performance.now();
  expect((await sandbox.run(["install", "--all"], { cwd: other })).code).toBe(0);
  const elapsed = performance.now() - started;
  sandbox.record(`${String(skills.length)} skills en ${elapsed.toFixed(0)} ms`);
  expect(elapsed).toBeLessThan(15_000);
});

test.concurrent("avisa, actualiza y elimina las skills publicadas", async () => {
  const { sandbox, expected, skills } = await realSandbox();
  using _ = sandbox;
  const [edited = "", ...others] = skills;
  sandbox.write(`${CLAUDE}/ajena/SKILL.md`, "de otra persona");
  expect((await sandbox.run(["install", "--all"])).code).toBe(0);
  sandbox.write(`${CLAUDE}/${edited}/SKILL.md`, "mi edición");

  using list = sandbox.terminal(["list"]);
  const listed = await list.finish();
  expect(listed.code).toBe(0);
  expect(listed.text).toContain("Hay 1 skill nueva o distinta");

  using menu = sandbox.terminal([]);
  await menu.waitFor("Actualizar skills (1)");
  await menu.choose("Actualizar skills (1)");
  await menu.waitFor("¿Qué skills quieres actualizar?");
  await menu.waitFor(`[x] ${edited}`);
  menu.send(KEYS.enter);
  await menu.waitUntil(
    "la pregunta",
    (screen) => screen.includes("¿Las actualizo?") && screen.includes("Cancelar"),
  );
  await menu.choose("Actualizar");
  expect((await menu.finish()).code).toBe(0);
  for (const folder of FOLDERS) {
    for (const name of skills) {
      expect(readFiles(join(sandbox.path(folder), name))).toEqual(readFiles(join(expected, name)));
    }
  }

  expect((await sandbox.run(["remove", "--yes", edited])).code).toBe(0);
  expect(sandbox.names(AGENTS)).toEqual(others);
  expect((await sandbox.run(["remove", "--all", "--yes"])).code).toBe(0);
  expect(sandbox.names(AGENTS)).toEqual([]);
  expect(sandbox.names(CLAUDE)).toEqual(["ajena"]);
  expect(readFileSync(sandbox.path(`${CLAUDE}/ajena/SKILL.md`), "utf8")).toBe("de otra persona");
});

function gh(repository: string, path: string, filter: string): string {
  const run = Bun.spawnSync(["gh", "api", `repos/${repository}${path}`, "--jq", filter]);
  if (!run.success) throw new Error(run.stderr.toString());
  return run.stdout.toString().trim();
}

test.concurrent.each(["dper94/dper-stack", "dper94/dper-stack-cli"])(
  "%s es público y está protegido",
  async (repository) => {
    expect((await fetch(`https://github.com/${repository}`)).status).toBe(200);
    const state = '[.full_name, .visibility, .license.spdx_id, .default_branch] | join(" ")';
    expect(gh(repository, "", state)).toBe(`${repository} public MIT main`);
    const scanning =
      '.security_and_analysis | [.secret_scanning.status, .secret_scanning_push_protection.status] | join(" ")';
    expect(gh(repository, "", scanning)).toBe("enabled enabled");
    expect(gh(repository, "/rules/branches/main", '[.[].type] | sort | join(" ")')).toBe(
      "deletion non_fast_forward pull_request",
    );
    const id = gh(repository, "/rulesets", ".[0].id");
    const rules = '[.enforcement, (.bypass_actors | length), .current_user_can_bypass] | join(" ")';
    expect(gh(repository, `/rulesets/${id}`, rules)).toBe("active 0 never");
  },
);
