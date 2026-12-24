import { expect, test } from "bun:test";
import { writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { BINARY, evidenceFolder } from "../support/sandbox.ts";

const INSTALLER = resolve(import.meta.dir, "../../install.sh");
const LIST = "/dper-stack list";
const EMULATED = `set -e
apt-get update -qq
apt-get install -y -qq qemu-user >/dev/null 2>&1
qemu-x86_64 -cpu Nehalem ${LIST}`;

const evidence = evidenceFolder("T-18");

async function runIn(
  image: string,
  script: string,
): Promise<{ code: number | null; stdout: string; stderr: string }> {
  const mounts = [
    ...["--volume", `${BINARY}:/dper-stack:ro`],
    ...["--volume", `${INSTALLER}:/install.sh:ro`],
  ];
  const child = Bun.spawn(["docker", "run", "--rm", ...mounts, image, "sh", "-c", script], {
    stdio: ["ignore", "pipe", "pipe"],
  });
  const [stdout, stderr] = await Promise.all([child.stdout.text(), child.stderr.text()]);
  await child.exited;
  writeFileSync(
    join(evidence, "transcripcion.txt"),
    `$ ${image}: ${script}\n${stdout}${stderr}[código ${String(child.exitCode)}]\n\n`,
    { flag: "a" },
  );
  return { code: child.exitCode, stdout, stderr };
}

test.concurrent.each([
  ["debian:stable-slim", LIST],
  ["ubuntu:20.04", LIST],
  ["debian:stable-slim", EMULATED],
])("lista las skills en %s con «%s»", async (image, script) => {
  const { code, stdout, stderr } = await runIn(image, script);
  expect(stderr).not.toContain("Error");
  expect(code).toBe(0);
  expect(stdout.split("\n")).toContain("idea-to-spec");
});

test.concurrent("en Alpine el instalador explica que hace falta glibc", async () => {
  const listing = "find / -xdev | sort | sha256sum";
  const { code, stdout, stderr } = await runIn(
    "alpine:latest",
    `${listing}; sh < /install.sh; code=$?; ${listing}; exit $code`,
  );
  expect(stderr).toContain("necesita glibc 2.17 o posterior");
  expect(code).toBe(1);
  const [before, after] = stdout.trim().split("\n");
  expect(after).toBe(before ?? "");
});
