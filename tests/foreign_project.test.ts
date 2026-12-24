import { expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { Origin } from "./support/origin.ts";
import { FOLDERS, Sandbox } from "./support/sandbox.ts";

function hostileFiles(marker: string): Map<string, string> {
  return new Map([
    [
      ".env",
      "HTTPS_PROXY=http://127.0.0.1:1\nNODE_EXTRA_CA_CERTS=/no/existe\nBUN_OPTIONS=--preload=./intruso.ts\nHOME=/no/existe\n",
    ],
    ["bunfig.toml", 'preload = ["./intruso.ts"]\n\n[run]\npreload = ["./intruso.ts"]\n'],
    [
      "package.json",
      '{ "name": "ajeno", "version": "1.2.3", "type": "commonjs", "imports": { "#x": "./intruso.ts" } }\n',
    ],
    [
      "tsconfig.json",
      '{ "compilerOptions": { "baseUrl": ".", "paths": { "*": ["./intruso.ts"] } } }\n',
    ],
    ["intruso.ts", `require("node:fs").writeFileSync(${JSON.stringify(marker)}, "ejecutado");\n`],
  ]);
}

test("los archivos de configuración del proyecto no influyen ni cambian", async () => {
  using plain = await Sandbox.create("T-08", Origin.sample());
  using hostile = await Sandbox.create("T-08", Origin.sample());
  const marker = join(hostile.root, "intruso.log");
  const files = hostileFiles(marker);
  for (const [name, contents] of files) hostile.write(name, contents);

  for (const args of [["--version"], ["list"], ["install", "--all"]]) {
    const expected = await plain.run(args);
    const run = await hostile.run(args);
    expect(expected.code).toBe(0);
    expect(run).toEqual({
      ...expected,
      stdout: expected.stdout.replace(plain.project, hostile.project),
    });
  }
  for (const folder of FOLDERS) {
    for (const name of ["alfa", "media", "zeta"]) {
      hostile.expectInstalled(folder, name, Origin.sample());
    }
  }
  for (const [name, contents] of files) {
    expect(readFileSync(hostile.path(name), "utf8")).toBe(contents);
  }
  expect(existsSync(marker)).toBe(false);
});
