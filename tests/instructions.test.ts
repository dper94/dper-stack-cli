import { expect, test } from "bun:test";
import { readFileSync, symlinkSync } from "node:fs";
import { Origin } from "./support/origin.ts";
import { AGENTS, CLAUDE, Sandbox, type Run } from "./support/sandbox.ts";

const HEADING = "## Descripción del proyecto\n\n";
const RULES = "## 1. Reglas\n\n- Una\n";
const DESCRIPTION = "Una tienda.\n\n```sh\n# arrancar\nmake\n```\n\n";
const TEMPLATE = `${HEADING}[DESCRIPCIÓN DEL PROYECTO]\n\n${RULES}`;
const NEWER = `${TEMPLATE}- Dos\n`;
const DESCRIBED = `${HEADING}${DESCRIPTION}${RULES}`;
const DESCRIBED_NEWER = `${DESCRIBED}- Dos\n`;
const FOREIGN = "# Mi proyecto\n\n- Mis reglas\n";
const IMPORT = "@AGENTS.md\n";

function withInstructions(text: string): Origin {
  return Origin.sample().file("AGENTS.md", text);
}

async function create(): Promise<Sandbox> {
  return await Sandbox.create("T-05", withInstructions(TEMPLATE));
}

function read(sandbox: Sandbox, file: string): string {
  return readFileSync(sandbox.path(file), "utf8");
}

async function succeed(sandbox: Sandbox, args: string[]): Promise<Run> {
  const run = await sandbox.run(args);
  expect(run).toMatchObject({ code: 0 });
  return run;
}

test("se lista y se instala por su nombre", async () => {
  using sandbox = await create();
  expect((await succeed(sandbox, ["list"])).stdout).toBe("AGENTS.md\nalfa\nmedia\nzeta\n");
  const run = await succeed(sandbox, ["install", "AGENTS.md"]);
  expect(run.stdout).toContain(
    "\nRaíz del proyecto\n  nueva         AGENTS.md\n  nueva         CLAUDE.md\n",
  );
  expect(sandbox.names("")).toEqual(["AGENTS.md", "CLAUDE.md"]);
  expect(read(sandbox, "AGENTS.md")).toBe(TEMPLATE);
  expect(read(sandbox, "CLAUDE.md")).toBe(IMPORT);
  expect((await succeed(sandbox, ["install", "AGENTS.md"])).stdout).toContain("sin cambios");
});

test("CLAUDE.md solo se crea cuando hace falta", async () => {
  using codex = await create();
  await succeed(codex, ["install", "--all", "--tools", "codex"]);
  expect(codex.exists("AGENTS.md")).toBe(true);
  expect(codex.exists("CLAUDE.md")).toBe(false);

  for (const file of ["CLAUDE.md", ".claude/CLAUDE.md"]) {
    using sandbox = await create();
    sandbox.write(file, "mío");
    await succeed(sandbox, ["install", "--all", "--yes"]);
    expect(read(sandbox, file)).toBe("mío");
    expect(sandbox.exists("AGENTS.md")).toBe(true);
    expect(sandbox.exists("CLAUDE.md")).toBe(file === "CLAUDE.md");
  }
});

test("si falta, update --skills lo añade", async () => {
  using sandbox = await Sandbox.create("T-05", Origin.sample());
  await succeed(sandbox, ["install", "--all"]);
  sandbox.setOrigin(withInstructions(TEMPLATE));
  const refused = await sandbox.run(["update", "--skills"]);
  expect(refused.code).toBe(1);
  expect(refused.stderr).toContain("  AGENTS.md (nueva)\n  CLAUDE.md (nueva)\n");
  await succeed(sandbox, ["update", "--skills", "--yes"]);
  expect(read(sandbox, "AGENTS.md")).toBe(TEMPLATE);
  expect(read(sandbox, "CLAUDE.md")).toBe(IMPORT);
});

test("actualizar conserva la descripción del proyecto", async () => {
  using sandbox = await create();
  await succeed(sandbox, ["install", "--all"]);
  sandbox.write("AGENTS.md", DESCRIBED);
  expect((await succeed(sandbox, ["update", "--skills"])).stdout).toContain("ya están al día");

  sandbox.setOrigin(withInstructions(NEWER));
  const refused = await sandbox.run(["update", "--skills"]);
  expect(refused.code).toBe(1);
  expect(refused.stderr).toContain("  AGENTS.md (se conserva la descripción del proyecto)\n");
  expect(read(sandbox, "AGENTS.md")).toBe(DESCRIBED);

  await succeed(sandbox, ["update", "--skills", "--yes"]);
  expect(read(sandbox, "AGENTS.md")).toBe(DESCRIBED_NEWER);
  expect((await succeed(sandbox, ["update", "--skills"])).stdout).toContain("ya están al día");
});

test("un archivo ajeno no se actualiza ni se elimina", async () => {
  using sandbox = await create();
  sandbox.write("AGENTS.md", FOREIGN);
  await succeed(sandbox, ["install", "alfa"]);
  await succeed(sandbox, ["update", "--skills", "--yes"]);
  expect(read(sandbox, "AGENTS.md")).toBe(FOREIGN);
  expect(sandbox.exists("CLAUDE.md")).toBe(false);
  expect((await sandbox.run(["remove", "AGENTS.md", "--yes"])).code).toBe(1);
  await succeed(sandbox, ["remove", "--all", "--yes"]);
  expect(read(sandbox, "AGENTS.md")).toBe(FOREIGN);

  const refused = await sandbox.run(["install", "AGENTS.md"]);
  expect(refused.code).toBe(1);
  expect(refused.stderr).toContain("  AGENTS.md (no viene de dper-stack: se perderá entero)\n");
  expect(read(sandbox, "AGENTS.md")).toBe(FOREIGN);
  await succeed(sandbox, ["install", "AGENTS.md", "--yes"]);
  expect(read(sandbox, "AGENTS.md")).toBe(TEMPLATE);
});

test("no sigue enlaces", async () => {
  using sandbox = await create();
  sandbox.write("CLAUDE.md", FOREIGN);
  symlinkSync("CLAUDE.md", sandbox.path("AGENTS.md"));
  const run = await sandbox.run(["install", "--all", "--yes"]);
  expect(run.code).toBe(1);
  expect(run.stderr).toContain("debe ser un archivo normal, pero es un enlace o una carpeta.");
  expect(sandbox.exists(CLAUDE)).toBe(false);
  await succeed(sandbox, ["install", "alfa"]);
  await succeed(sandbox, ["update", "--skills", "--yes"]);
  expect(read(sandbox, "CLAUDE.md")).toBe(FOREIGN);
});

test("eliminar borra solo lo que se instaló", async () => {
  using sandbox = await create();
  await succeed(sandbox, ["install", "--all"]);
  sandbox.write("AGENTS.md", DESCRIBED);
  const refused = await sandbox.run(["remove", "AGENTS.md"]);
  expect(refused.code).toBe(1);
  expect(refused.stderr).toContain("  AGENTS.md (distinta: puede tener cambios tuyos)\n");
  await succeed(sandbox, ["remove", "AGENTS.md", "--yes"]);
  expect(sandbox.exists("AGENTS.md")).toBe(false);
  expect(sandbox.exists("CLAUDE.md")).toBe(false);
  expect(sandbox.names(AGENTS)).toHaveLength(3);

  await succeed(sandbox, ["install", "AGENTS.md"]);
  sandbox.write("CLAUDE.md", "@AGENTS.md\nmío\n");
  await succeed(sandbox, ["remove", "--all", "--yes"]);
  expect(sandbox.exists("AGENTS.md")).toBe(false);
  expect(read(sandbox, "CLAUDE.md")).toBe("@AGENTS.md\nmío\n");
});
