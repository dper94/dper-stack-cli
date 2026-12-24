import { expect, test } from "bun:test";
import { mkdirSync, readFileSync, readdirSync, rmSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { Computer, SHELLS } from "./support/computer.ts";
import {
  CHECKSUM_NAME,
  COMPRESSED_NAME,
  LATEST_URL,
  RELEASES_URL,
  lock,
  readFiles,
  runnableRelease,
  snapshot,
  type Release,
  type Run,
} from "./support/sandbox.ts";

const TOOLS = [
  ...["uname", "getconf", "curl", "gzip", "sha256sum", "mktemp"],
  ...["mkdir", "chmod", "mv", "rm", "grep", "tail"],
];

const VALID = runnableRelease("99.0.0");

function changed(changes: Record<string, Uint8Array | undefined>): Release {
  const files = new Map(VALID.files);
  for (const [name, contents] of Object.entries(changes)) {
    if (contents === undefined) files.delete(name);
    else files.set(name, contents);
  }
  return { tag: VALID.tag, files };
}

function compressed(): Buffer {
  return Buffer.from(VALID.files.get(COMPRESSED_NAME) ?? []);
}

async function prepare(shell: string): Promise<{ computer: Computer; check: Check }> {
  const computer = await Computer.create("T-16", shell);
  computer.installOld();
  const old = readFileSync(computer.program, "utf8");
  return {
    computer,
    check: (run, expected) => {
      expect(run.stderr).toContain(expected);
      expect(run.code).toBe(1);
      expect(readFiles(computer.home)).toEqual(new Map([[".local/bin/dper-stack", old]]));
    },
  };
}

type Check = (run: Run, expected: string) => void;

test.each(SHELLS)("explica qué sistema hace falta sin tocar nada con %s", async (shell) => {
  const { computer, check } = await prepare(shell);
  using _ = computer;
  const before = snapshot(computer.home);
  const variables = { PATH: computer.readyPath };

  for (const [system, machine] of [
    ["Darwin", "arm64"],
    ["Linux", "aarch64"],
  ] as const) {
    computer.sandbox.addCommand(
      "uname",
      `#!/bin/sh\nif [ "$1" = -s ]; then echo ${system}; else echo ${machine}; fi\n`,
    );
    const run = await computer.install(variables);
    check(run, `${system} ${machine}`);
    expect(run.stderr).toContain("Linux x86_64");
  }
  rmSync(join(computer.sandbox.root, "bin/uname"));

  for (const answer of [
    "echo 'getconf: GNU_LIBC_VERSION: unknown variable' >&2; exit 1",
    "exit 0",
    "echo undefined",
    "echo 'glibc 2.16'",
    "echo 'glibc 2.5.1'",
    "echo 'glibc 1.99'",
    "echo 'glibc 2.x'",
    "echo 'musl 2.17'",
  ]) {
    computer.sandbox.addCommand("getconf", `#!/bin/sh\n${answer}\n`);
    check(await computer.install(variables), "necesita glibc 2.17 o posterior");
  }
  expect(computer.sandbox.github.requests.every(({ url }) => url.endsWith("/install.sh"))).toBe(
    true,
  );
  rmSync(join(computer.sandbox.root, "bin/getconf"));

  for (const missing of TOOLS) {
    const tools = join(computer.sandbox.root, `sin-${missing}`);
    mkdirSync(tools);
    for (const tool of TOOLS) {
      if (tool !== missing) symlinkSync(`/usr/bin/${tool}`, join(tools, tool));
    }
    const run = await computer.sh(`. '${computer.script}'`, { PATH: tools });
    check(run, missing === "getconf" ? "glibc 2.17" : `hace falta «${missing}»`);
  }
  expect(snapshot(computer.home)).toEqual(before);

  for (const version of ["2.17", "2.41", "3.0"]) {
    computer.sandbox.addCommand("getconf", `#!/bin/sh\necho 'glibc ${version}'\n`);
    expect((await computer.install(variables)).code).toBe(0);
    expect(computer.installedVersion()).toBe("dper-stack 99.0.0");
    computer.installOld();
  }
});

test.each(SHELLS)("rechaza una descarga no válida con %s", async (shell) => {
  const { computer, check } = await prepare(shell);
  using _ = computer;
  const variables = { PATH: computer.readyPath };
  const damaged = compressed();
  damaged[damaged.length - 6] = (damaged[damaged.length - 6] ?? 0) ^ 0xff;
  const other = runnableRelease("98.0.0").files;

  for (const [release, expected] of [
    [changed({ [COMPRESSED_NAME]: damaged }), "la descarga no es válida"],
    [changed({ [COMPRESSED_NAME]: compressed().subarray(0, 30) }), "la descarga no es válida"],
    [changed({ [COMPRESSED_NAME]: Buffer.from("no es gzip") }), "la descarga no es válida"],
    [changed({ [COMPRESSED_NAME]: other.get(COMPRESSED_NAME) }), "no coincide con su suma"],
    [changed({ [CHECKSUM_NAME]: other.get(CHECKSUM_NAME) }), "no coincide con su suma"],
    [changed({ [CHECKSUM_NAME]: new Uint8Array() }), "no coincide con su suma"],
    [changed({ [COMPRESSED_NAME]: undefined }), "GitHub no tiene disponible"],
    [changed({ [CHECKSUM_NAME]: undefined }), "GitHub no tiene disponible"],
    ...["nightly", "v1.2", "v1.2.3-beta", "v1.2.3/../x"].map((tag): [Release, string] => [
      { ...VALID, tag },
      "no se pudo reconocer",
    ]),
  ] satisfies [Release, string][]) {
    computer.sandbox.setRelease(release);
    check(await computer.install(variables), expected);
  }

  for (const url of [LATEST_URL, `${RELEASES_URL}/download/${VALID.tag}/${COMPRESSED_NAME}`]) {
    computer.sandbox.setRelease(VALID);
    computer.sandbox.setAnswer(url, { kind: "disconnect" });
    check(await computer.install(variables), "Revisa tu conexión");
  }
  computer.sandbox.setAnswer(LATEST_URL, {
    kind: "response",
    status: 302,
    location: RELEASES_URL,
  });
  check(await computer.install(variables), "todavía no hay ninguna versión");

  computer.sandbox.setRelease(VALID);
  {
    using _locked = lock(computer.folder);
    check(await computer.install(variables), computer.folder);
  }
  rmSync(computer.program);
  mkdirSync(computer.program);
  const run = await computer.install(variables);
  expect(run.code).toBe(1);
  expect(run.stderr).toContain("es una carpeta");
  expect(readdirSync(computer.program)).toEqual([]);
  expect(computer.leftovers()).toEqual([]);
});
