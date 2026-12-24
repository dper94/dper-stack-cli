import { describe, expect, test } from "bun:test";
import { chmodSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Answer } from "./support/github.ts";
import { Origin } from "./support/origin.ts";
import { FOLDERS, LATEST_URL, SKILLS_URL, Sandbox, runnableRelease } from "./support/sandbox.ts";

const TOKEN = "ghp_tokenficticio1234567890";
const UNREACHABLE = "no se pudo conectar con GitHub. Revisa tu conexión y vuelve a intentarlo.\n";

function addFakePrograms(sandbox: Sandbox): { PATH: string } {
  const bin = join(sandbox.root, "bin");
  mkdirSync(bin);
  for (const name of ["curl", "gh", "wget", "sh", "tar", "gzip"]) {
    const path = join(bin, name);
    writeFileSync(
      path,
      `#!/bin/bash\necho "${name} $*" >> '${sandbox.root}/programs.log'\nexit 1\n`,
    );
    chmodSync(path, 0o755);
  }
  return { PATH: `${bin}:/usr/bin:/bin` };
}

test("descarga por el proxy, sin programas externos ni datos privados", async () => {
  using sandbox = await Sandbox.create("T-07", Origin.sample());
  sandbox.write("secreto.txt", "contenido privado");
  sandbox.installCopy();
  sandbox.setRelease(runnableRelease("99.0.0"));
  const environment = {
    ...addFakePrograms(sandbox),
    GH_TOKEN: TOKEN,
    GITHUB_TOKEN: TOKEN,
  };
  const newer = Origin.sample().file("alfa/SKILL.md", "# Alfa 2\n");
  for (const args of [["list"], ["install", "--all"], ["update", "--skills", "--yes"]]) {
    if (args[0] === "update") sandbox.setOrigin(newer);
    expect(await sandbox.run(args, { environment })).toMatchObject({ code: 0 });
  }
  for (const folder of FOLDERS) sandbox.expectInstalled(folder, "alfa", newer);
  for (const args of [["remove", "--all", "--yes"], ["update"]]) {
    expect(await sandbox.run(args, { environment })).toMatchObject({ code: 0 });
  }

  expect(existsSync(join(sandbox.root, "programs.log"))).toBe(false);
  expect(new Set(sandbox.github.tunnels)).toEqual(new Set(["github.com:443"]));
  expect(sandbox.github.requests).toHaveLength(7);
  for (const { method, url, headers } of sandbox.github.requests) {
    expect(method).toBe("GET");
    expect(url).toStartWith("https://github.com/dper94/");
    expect(Object.fromEntries(headers)).toEqual({
      accept: "*/*",
      "accept-encoding": "identity",
      connection: "keep-alive",
      host: "github.com",
      "user-agent": "dper-stack",
    });
  }
});

test("rechaza un certificado no válido, aunque el entorno pida ignorarlo", async () => {
  using sandbox = await Sandbox.create("T-07", Origin.sample());
  for (const environment of [
    { NODE_EXTRA_CA_CERTS: "" },
    { NODE_EXTRA_CA_CERTS: "", NODE_TLS_REJECT_UNAUTHORIZED: "0" },
  ]) {
    for (const args of [["list"], ["install", "--all"], ["update"]]) {
      const run = await sandbox.run(args, { environment });
      expect(run.code).toBe(1);
      expect(run.stderr).toContain(
        `${UNREACHABLE}Detalle: el certificado del servidor no es válido`,
      );
    }
  }
  expect(sandbox.github.requests).toEqual([]);
  expect(sandbox.snapshot().size).toBe(0);
});

test("solo sigue redirecciones por HTTPS a dominios de GitHub", async () => {
  using sandbox = await Sandbox.create("T-07", Origin.sample());
  const target = "https://codeload.github.com/dper94/dper-stack/tar.gz/HEAD";
  const redirect = (location: string): Answer => ({ kind: "response", status: 302, location });
  sandbox.setAnswer(target, {
    kind: "response",
    status: 200,
    body: Origin.sample().tarball(),
  });
  sandbox.setAnswer(SKILLS_URL, redirect(target));
  expect((await sandbox.run(["list"])).stdout).toBe("alfa\nmedia\nzeta\n");

  sandbox.github.tunnels.length = 0;
  for (const location of [
    "http://codeload.github.com/dper94/dper-stack/tar.gz/HEAD",
    "https://example.com/HEAD.tar.gz",
    "https://github.com.example.com/HEAD.tar.gz",
    "https://notgithub.com/HEAD.tar.gz",
    "https://usuario@github.com/HEAD.tar.gz",
    "https://github.com:8443/HEAD.tar.gz",
  ]) {
    sandbox.setAnswer(SKILLS_URL, redirect(location));
    sandbox.setAnswer(LATEST_URL, redirect(location));
    for (const args of [["list"], ["update"]]) {
      const run = await sandbox.run(args);
      expect(run.code).toBe(1);
      expect(run.stderr).toContain(
        `${UNREACHABLE}Detalle: GitHub redirigió la descarga a una dirección no permitida\n`,
      );
    }
  }
  expect(new Set(sandbox.github.tunnels)).toEqual(new Set(["github.com:443"]));

  sandbox.setAnswer(SKILLS_URL, redirect(SKILLS_URL));
  expect((await sandbox.run(["list"])).stderr).toContain("Detalle: demasiadas redirecciones\n");
});

test("un proxy caído es un fallo de conexión", async () => {
  using sandbox = await Sandbox.create("T-07", Origin.sample());
  const environment = { HTTPS_PROXY: "http://127.0.0.1:1" };
  const run = await sandbox.run(["list"], { environment });
  expect(run.code).toBe(1);
  expect(run.stderr).toContain(`${UNREACHABLE}Detalle: el servidor o el proxy rechazó la conexión`);
  expect(sandbox.github.tunnels).toEqual([]);
});

describe.concurrent("tiempo agotado", () => {
  const partial = Origin.sample().tarball().subarray(0, 100);
  test.each([
    ["una descarga sin respuesta", SKILLS_URL, { kind: "hang" }, ["list"], 30],
    ["una descarga detenida a medias", SKILLS_URL, { kind: "hang", partial }, ["list"], 30],
    ["la consulta de la versión", LATEST_URL, { kind: "hang" }, ["update"], 15],
  ] as const)("corta %s", async (_, url, answer, args, seconds) => {
    using sandbox = await Sandbox.create("T-07", Origin.sample());
    sandbox.setAnswer(url, answer);
    const started = performance.now();
    const run = await sandbox.run(args);
    const elapsed = (performance.now() - started) / 1000;
    expect(run.code).toBe(1);
    expect(run.stderr).toContain(
      `${UNREACHABLE}Detalle: GitHub no respondió en ${String(seconds)} segundos\n`,
    );
    expect(elapsed).toBeGreaterThanOrEqual(seconds);
    expect(elapsed).toBeLessThan(seconds + 3);
  });
});
