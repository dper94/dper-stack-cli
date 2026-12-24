import { resolve } from "node:path";

const root = resolve(import.meta.dir, "..");

const build = Bun.spawnSync(
  [
    process.execPath,
    "build",
    "--compile",
    "--aot",
    "--trim",
    "--target=bun-linux-x64-baseline",
    "--no-compile-autoload-dotenv",
    "--no-compile-autoload-bunfig",
    "--no-compile-autoload-tsconfig",
    "--no-compile-autoload-package-json",
    "--outfile=dist/dper-stack",
    "src/main.ts",
  ],
  { cwd: root, stdio: ["ignore", "inherit", "inherit"] },
);
process.exitCode = build.exitCode ?? 1;
