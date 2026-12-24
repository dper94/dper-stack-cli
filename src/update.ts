import manifest from "../package.json" with { type: "json" };

export const CLI_REPOSITORY = "dper94/dper-stack-cli";

export type Version = { major: number; minor: number; patch: number };

export const installedVersion = readInstalledVersion();

export function parseVersion(text: string): Version | undefined {
  const [, major, minor, patch] = /^(\d+)\.(\d+)\.(\d+)$/.exec(text) ?? [];
  if (major === undefined || minor === undefined || patch === undefined) return undefined;
  return { major: Number(major), minor: Number(minor), patch: Number(patch) };
}

export function formatVersion({ major, minor, patch }: Version): string {
  return [major, minor, patch].join(".");
}

function readInstalledVersion(): Version {
  const version = parseVersion(manifest.version);
  if (version === undefined) throw new Error("package.json no declara MAYOR.MENOR.PARCHE");
  return version;
}
