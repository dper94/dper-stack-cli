import { expect, test } from "bun:test";
import {
  chmodSync,
  cpSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { createHash } from "node:crypto";
import { join, resolve } from "node:path";
import { gunzipSync } from "node:zlib";
import manifest from "../../package.json" with { type: "json" };
import { INSTALLER } from "../support/computer.ts";
import { Origin } from "../support/origin.ts";
import {
  CHECKSUM_NAME,
  COMPRESSED_NAME,
  LATEST_URL,
  PROGRAM_NAME,
  RELEASES_URL,
  Sandbox,
} from "../support/sandbox.ts";

const REPOSITORY = resolve(import.meta.dir, "../..");
const CURRENT = manifest.version;
const TEN_MEGABITS = "1250000";

async function realSandbox(): Promise<Sandbox> {
  const sandbox = await Sandbox.create("T-22", new Origin());
  sandbox.useRealNetwork();
  return sandbox;
}

async function download(version: string, name: string): Promise<Buffer> {
  const response = await fetch(`${RELEASES_URL}/download/v${version}/${name}`);
  expect(response.status).toBe(200);
  return Buffer.from(await response.arrayBuffer());
}

function sha256(contents: Buffer): string {
  return `${createHash("sha256").update(contents).digest("hex")}  ${PROGRAM_NAME}\n`;
}

async function installPublished(sandbox: Sandbox, version: string): Promise<void> {
  const [program, checksum] = await Promise.all([
    download(version, PROGRAM_NAME),
    download(version, CHECKSUM_NAME),
  ]);
  expect(sha256(program)).toBe(checksum.toString());
  const folder = join(sandbox.root, "programs");
  mkdirSync(folder);
  sandbox.program = join(folder, "dper-stack");
  writeFileSync(sandbox.program, program, { mode: 0o755 });
}

test.concurrent("la release contiene el binario, su suma y la copia comprimida", async () => {
  using sandbox = await realSandbox();
  const latest = await fetch(LATEST_URL, { redirect: "manual" });
  expect(latest.headers.get("location")).toBe(`${RELEASES_URL}/tag/v${CURRENT}`);
  const [program, checksum, compressed] = await Promise.all([
    download(CURRENT, PROGRAM_NAME),
    download(CURRENT, CHECKSUM_NAME),
    download(CURRENT, COMPRESSED_NAME),
  ]);
  expect(sha256(program)).toBe(checksum.toString());
  expect(gunzipSync(compressed).equals(program)).toBe(true);
  expect(compressed.length).toBeLessThanOrEqual(30_000_000);
  sandbox.program = join(sandbox.root, "dper-stack");
  writeFileSync(sandbox.program, program, { mode: 0o755 });
  expect((await sandbox.run(["--version"])).stdout).toBe(`dper-stack ${CURRENT}\n`);
});

test.concurrent.each(["0.7.0", "0.6.0"])(
  "la %s se actualiza y lista las skills",
  async (version) => {
    using sandbox = await realSandbox();
    await installPublished(sandbox, version);
    sandbox.write(".claude/skills/idea-to-spec/SKILL.md", "mi edición");
    const before = sandbox.snapshot();
    const environment: Record<string, string> = {};
    if (version === "0.6.0") {
      const token = Bun.spawnSync(["gh", "auth", "token"]);
      expect(token.success).toBe(true);
      environment["GH_TOKEN"] = token.stdout.toString().trim();
    }

    const update = await sandbox.run(["update"], { environment });
    expect(update.stderr).not.toContain("Error");
    expect(update.code).toBe(0);
    expect(update.stdout + update.stderr).toContain(`de la ${version} a la ${CURRENT}`);
    expect(readFileSync(sandbox.program).equals(await download(CURRENT, PROGRAM_NAME))).toBe(true);
    expect(statSync(sandbox.program).mode & 0o777).toBe(0o755);
    expect(sandbox.snapshot()).toEqual(before);

    const list = await sandbox.run(["list"]);
    expect(list.code).toBe(0);
    expect(list.stdout.split("\n")).toContain("idea-to-spec");
    const again = await sandbox.run(["update"]);
    expect(again.code).toBe(0);
    expect(again.stdout + again.stderr).toContain("No hay ninguna versión más nueva");
  },
);

test.concurrent("una copia antigua avisa y se actualiza desde el menú", async () => {
  using sandbox = await realSandbox();
  const source = join(sandbox.root, "codigo");
  mkdirSync(source);
  for (const name of ["src", "assets", "scripts", "tsconfig.json"]) {
    cpSync(join(REPOSITORY, name), join(source, name), { recursive: true });
  }
  symlinkSync(join(REPOSITORY, "node_modules"), join(source, "node_modules"));
  writeFileSync(join(source, "package.json"), JSON.stringify({ ...manifest, version: "0.1.9" }));
  expect(Bun.spawnSync([process.execPath, "scripts/build.ts"], { cwd: source }).success).toBe(true);
  sandbox.program = join(source, "dist/dper-stack");
  const notice = `Hay una versión nueva: ${CURRENT} (tienes la 0.1.9)`;

  using list = sandbox.terminal(["list"]);
  const listed = await list.finish();
  expect(listed.code).toBe(0);
  expect(listed.text).toContain(notice);

  using menu = sandbox.terminal([]);
  await menu.waitFor(notice);
  await menu.choose(`Actualizar a ${CURRENT}`);
  expect((await menu.finish()).code).toBe(0);
  expect(readFileSync(sandbox.program).equals(await download(CURRENT, PROGRAM_NAME))).toBe(true);
});

test("el instalador termina en menos de 30 s a 10 Mbps", async () => {
  using sandbox = await realSandbox();
  sandbox.addCommand(
    "curl",
    `#!/bin/sh\nexec /usr/bin/curl --disable --limit-rate ${TEN_MEGABITS} "$@"\n`,
  );
  const script = join(sandbox.root, "install.sh");
  writeFileSync(script, INSTALLER);
  const home = join(sandbox.root, "home");
  chmodSync(script, 0o755);
  const started = performance.now();
  const run = Bun.spawnSync(["/bin/sh", script], {
    env: { PATH: `${join(sandbox.root, "bin")}:/usr/bin:/bin`, HOME: home, SHELL: "/bin/bash" },
  });
  const elapsed = performance.now() - started;
  sandbox.record(`Instalado en ${elapsed.toFixed(0)} ms a 10 Mbps\n${run.stdout.toString()}`);
  expect(run.stderr.toString()).toBe("");
  expect(run.exitCode).toBe(0);
  expect(elapsed).toBeLessThan(30_000);
  expect(readdirSync(join(home, ".local/bin"))).toEqual(["dper-stack"]);
});
