import { expect, test } from "bun:test";
import { readFileSync, renameSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import manifest from "../package.json" with { type: "json" };
import { Origin } from "./support/origin.ts";
import { CLAUDE, LATEST_URL, SKILLS_URL, Sandbox, runnableRelease } from "./support/sandbox.ts";

const NOTICE = `Hay una versión nueva: 99.0.0 (tienes la ${manifest.version}). Usa «dper-stack`;
const NEWER = Origin.sample()
  .file("alfa/SKILL.md", "# Alfa 2\n")
  .file("media/extra.md", "Archivo nuevo\n")
  .file("nueva/SKILL.md", "# Nueva\n");

type Shown = { text: string; stdout: string; milliseconds: number };

async function runInTerminal(sandbox: Sandbox, args: string[]): Promise<Shown> {
  const stdoutFile = join(sandbox.root, "salida.txt");
  using terminal = sandbox.terminal(args, { stdoutFile, cols: 120 });
  const { code, text } = await terminal.finish();
  const milliseconds = performance.now() - terminal.started;
  sandbox.record(`$ dper-stack ${args.join(" ")}\n${text}`);
  expect({ code, text }).toEqual({ code: 0, text });
  return { text, stdout: readFileSync(stdoutFile, "utf8"), milliseconds };
}

function countRequests(sandbox: Sandbox, wanted: string): number {
  return sandbox.github.requests.filter(({ url }) => url === wanted).length;
}

test.each([[["list"]], [["install", "--all"]]])("%p avisa de una versión nueva", async (args) => {
  using sandbox = await Sandbox.create("T-10", Origin.sample());
  sandbox.setRelease(runnableRelease("99.0.0"));
  const shown = await runInTerminal(sandbox, args);
  expect(shown.text.split("\n").at(-1)).toStartWith(NOTICE);
  expect(shown.stdout).not.toContain("99.0.0");
  if (args[0] === "list") expect(shown.stdout).toBe("alfa\nmedia\nzeta\n");

  const queries = countRequests(sandbox, LATEST_URL);
  const quiet = await sandbox.run(args);
  expect(quiet.code).toBe(0);
  expect(quiet.stdout + quiet.stderr).not.toContain("99.0.0");
  expect(countRequests(sandbox, LATEST_URL)).toBe(queries);

  const expectNoNotice = async (): Promise<number> => {
    const { text, milliseconds } = await runInTerminal(sandbox, args);
    expect(text).not.toContain("versión nueva");
    expect(text).not.toContain("Error");
    return milliseconds;
  };
  for (const version of [manifest.version, "0.0.9"]) {
    sandbox.setRelease(runnableRelease(version));
    await expectNoNotice();
  }
  sandbox.setAnswer(LATEST_URL, { kind: "disconnect" });
  await expectNoNotice();
  sandbox.setAnswer(LATEST_URL, { kind: "response", status: 404 });
  const normal = await expectNoNotice();
  sandbox.setAnswer(LATEST_URL, { kind: "hang" });
  const added = (await expectNoNotice()) - normal;
  sandbox.record(`la espera añadió ${added.toFixed(0)} ms`);
  expect(added).toBeGreaterThan(500);
  expect(added).toBeLessThan(1200);
});

test("una orden fallida no avisa ni espera", async () => {
  using sandbox = await Sandbox.create("T-10", Origin.sample());
  sandbox.setRelease(runnableRelease("99.0.0"));
  using terminal = sandbox.terminal(["install", "no-existe"]);
  const { code, text } = await terminal.finish();
  expect(code).toBe(1);
  expect(text).not.toContain("versión nueva");
});

test("list avisa de las skills nuevas o distintas", async () => {
  using sandbox = await Sandbox.create("T-10", Origin.sample());
  expect((await runInTerminal(sandbox, ["list"])).text).not.toContain("distinta");
  expect((await sandbox.run(["install", "--all"])).code).toBe(0);
  expect((await runInTerminal(sandbox, ["list"])).text).not.toContain("distinta");

  sandbox.setOrigin(NEWER);
  const downloads = countRequests(sandbox, SKILLS_URL);
  const shown = await runInTerminal(sandbox, ["list"]);
  expect(shown.text).toEndWith(
    "\n\nHay 3 skills nuevas o distintas. Usa «dper-stack update --skills».",
  );
  expect(shown.stdout).toBe("alfa\nmedia\nnueva\nzeta\n");
  expect(countRequests(sandbox, SKILLS_URL)).toBe(downloads + 1);
  const quiet = await sandbox.run(["list"]);
  expect(quiet.stdout + quiet.stderr).not.toContain("distinta");

  sandbox.setRelease(runnableRelease("99.0.0"));
  const both = await runInTerminal(sandbox, ["list"]);
  expect(both.text).toContain("Hay 3 skills nuevas o distintas.");
  expect(both.text).toContain(NOTICE);

  expect((await sandbox.run(["update", "--skills", "--yes", "alfa", "media"])).code).toBe(0);
  expect((await runInTerminal(sandbox, ["list"])).text).toContain("Hay 1 skill nueva o distinta.");

  const [path, outside] = [sandbox.path(`${CLAUDE}/zeta`), join(sandbox.root, "fuera")];
  renameSync(path, outside);
  symlinkSync(outside, path);
  const linked = await runInTerminal(sandbox, ["list"]);
  expect(linked.text).not.toContain("distinta");
  expect(linked.text).not.toContain("Error");
});
