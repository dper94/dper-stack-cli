import { expect, test } from "bun:test";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { Computer, README, UNINSTALL_COMMANDS } from "./support/computer.ts";
import { readFiles } from "./support/sandbox.ts";

const REPOSITORY = resolve(import.meta.dir, "..");
const AGENTS = readFileSync(join(REPOSITORY, "AGENTS.md"), "utf8");

test("git no contiene código, configuración ni instrucciones de Rust", () => {
  const listing = Bun.spawnSync(["git", "ls-files"], { cwd: REPOSITORY });
  expect(listing.success).toBe(true);
  const files = listing.stdout.toString().trim().split("\n");
  expect(files).toContain("package.json");
  expect(
    files.filter((file) => /\.rs$|(^|\/)(Cargo\.|clippy|rust)|publish\.sh$|parity/.test(file)),
  ).toEqual([]);
  expect(AGENTS).not.toMatch(/\brust\b|cargo|clippy/i);
  expect(README).not.toMatch(/\brust\b|cargo (build|test|install)|Cargo\./i);
});

test("el README explica cómo instalar, actualizar, desarrollar y publicar", () => {
  for (const text of [
    "Linux x86_64 con glibc 2.17",
    "No funciona en Alpine",
    "Una copia `0.7.0` o anterior",
    "deja de arrancar",
    "dper-stack update",
    "repitiendo el de instalación",
    "~/.bashrc",
    "~/.zshrc",
    "~/.config/fish/config.fish",
    "DPER_STACK_NO_MODIFY_PATH=1",
    "La versión `0.6.0` y las anteriores necesitan",
    "Solo este paso necesita `gh`",
    "cargo uninstall dper-stack",
    "bun install",
    "bun run build",
    "bun run check",
    "bun run test ",
    "bun run test:real",
    "bun run release",
  ]) {
    expect(README).toContain(text);
  }
  expect(README).not.toMatch(/certificado|NODE_EXTRA_CA_CERTS/i);
  for (const document of [README, AGENTS]) {
    expect(document).toContain("dper94/dper-stack");
    expect(document).not.toContain("repositorio privado");
  }
});

test.each([
  ["bash", ".bashrc"],
  ["zsh", ".zshrc"],
  ["fish", ".config/fish/config.fish"],
])("los comandos de desinstalación deshacen la instalación en %s", async (shell, file) => {
  expect(UNINSTALL_COMMANDS).toHaveLength(4);
  const previous = "alias ll='ls -l'\nexport PATH=\"$HOME/otra:$PATH\"\n";
  using computer = await Computer.create("T-21", "dash");
  const path = join(computer.home, file);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, previous);
  expect((await computer.install({ SHELL: shell })).code).toBe(0);
  expect(readFileSync(path, "utf8")).not.toBe(previous);
  for (const command of UNINSTALL_COMMANDS) {
    if (!command.startsWith("rm ") && !command.endsWith(`~/${file}`)) continue;
    expect((await computer.sh(command)).code).toBe(0);
  }
  expect(readFiles(computer.home)).toEqual(new Map([[file, previous]]));
});
