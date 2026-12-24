import { resolve } from "node:path";

const root = resolve(import.meta.dir, "..");
const args = process.argv.slice(2);
const pattern = args.includes("--real") ? "tests/real/*.test.ts" : "tests/*.test.ts";
const names = args.filter((arg) => !arg.startsWith("--"));
const files = [...new Bun.Glob(pattern).scanSync(root)]
  .filter((file) => names.length === 0 || names.some((name) => file.endsWith(`/${name}.test.ts`)))
  .sort();

if (files.length === 0) {
  console.error("Error: no hay ningún test que ejecutar.");
  process.exitCode = 1;
} else {
  process.exitCode =
    (args.includes("--built") ? 0 : run(["scripts/build.ts"])) ||
    run(["test", "--parallel", "--timeout=60000", ...files.map((file) => `./${file}`)]);
}

function run(command: string[]): number {
  const child = Bun.spawnSync([process.execPath, ...command], {
    cwd: root,
    stdio: ["ignore", "inherit", "inherit"],
  });
  return child.exitCode ?? 1;
}
