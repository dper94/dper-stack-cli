import { expect, test } from "bun:test";
import { Origin } from "./support/origin.ts";
import { SKILLS_URL, Sandbox } from "./support/sandbox.ts";
import manifest from "../package.json" with { type: "json" };

const TOOLS = "claude, codex, antigravity, opencode";

test("list muestra los nombres ordenados del repositorio", async () => {
  using sandbox = await Sandbox.create("T-01", Origin.sample());

  const first = await sandbox.run(["list"]);
  expect(first).toEqual({
    code: 0,
    stdout: "alfa\nmedia\nzeta\n",
    stderr: "Descargando las skills de dper94/dper-stack...\n",
  });
  expect(sandbox.github.requests.map(({ method, url }) => [method, url])).toEqual([
    ["GET", SKILLS_URL],
  ]);

  sandbox.setOrigin(Origin.sample().file("beta/SKILL.md", "# Beta\n"));
  const second = await sandbox.run(["list"]);
  expect(second.stdout).toBe("alfa\nbeta\nmedia\nzeta\n");
});

test("la ayuda y la versión no necesitan red", async () => {
  using sandbox = await Sandbox.create("T-01", Origin.sample());
  for (const args of [["--help"], ["-h"], ["list", "--help"], ["install", "-h"]]) {
    const help = await sandbox.run(args);
    expect(help.code).toBe(0);
    expect(help.stdout).toStartWith("Uso:\n  dper-stack  ");
    expect(help.stderr).toBe("");
  }
  expect(await sandbox.run(["--version"])).toEqual({
    code: 0,
    stdout: `dper-stack ${manifest.version}\n`,
    stderr: "",
  });
  expect(sandbox.github.tunnels).toEqual([]);
});

test("cada orden mal escrita explica su error sin cambiar nada", async () => {
  using sandbox = await Sandbox.create("T-01", Origin.sample());
  sandbox.write("archivo.txt", "intacto");
  const before = sandbox.snapshot();
  const missingTools = `indica al menos una herramienta en --tools. Valores válidos: ${TOOLS}.`;
  const cases: [string[], string][] = [
    [["install"], "indica los nombres de las skills, o usa --all para elegirlas todas."],
    [["install", "--all", "alfa"], "usa --all o nombres de skills, pero no ambos a la vez."],
    [["install", "--all", "--tools", ""], missingTools],
    [["install", "--all", "--tools"], missingTools],
    [
      ["install", "--all", "--tools", "claude,vim"],
      `no existen estas herramientas: vim. Valores válidos: ${TOOLS}.`,
    ],
    [["install", "--all=si"], "la opción «--all» no admite un valor."],
    [["install", "--fuerza"], "la opción «--fuerza» no existe."],
    [["borrar"], "el comando «borrar» no existe."],
    [["list", "alfa"], "sobra el argumento «alfa»."],
  ];
  for (const [args, message] of cases) {
    const run = await sandbox.run(args);
    expect(run.code).toBe(1);
    expect(run.stdout).toBe("");
    expect(run.stderr).toStartWith(`Error: ${message}\n\nUso:\n`);
  }
  expect(sandbox.github.tunnels).toEqual([]);

  const unknown = await sandbox.run(["install", "nada", "alfa", "otra"]);
  expect(unknown.code).toBe(1);
  expect(unknown.stdout).toBe("");
  expect(unknown.stderr).toEndWith(
    "Error: no existen estas skills: nada, otra.\nDisponibles: alfa, media, zeta.\n",
  );
  expect(sandbox.snapshot()).toEqual(before);
});
