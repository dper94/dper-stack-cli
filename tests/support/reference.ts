import { appendFileSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { startFakeGithub, type Answer } from "./github.ts";

const [root] = process.argv.slice(2);
if (root === undefined) throw new Error("falta la carpeta del sandbox");

const github = await startFakeGithub(async ({ method, url, headers }) => {
  appendFileSync(join(root, "github.log"), `${method} ${url} ${[...headers.keys()].join(",")}\n`);
  return await answerWithScript(root, url);
});
const { HTTPS_PROXY, NODE_EXTRA_CA_CERTS } = github.environment;
process.stdout.write(`${HTTPS_PROXY}\n${NODE_EXTRA_CA_CERTS}\n`);
await Bun.stdin.text();
github.stop();
process.exit(0);

async function answerWithScript(sandbox: string, url: string): Promise<Answer> {
  const folder = mkdtempSync(join(sandbox, "respuesta-"));
  try {
    const output = join(folder, "body");
    const script = Bun.spawn(
      [
        ...[join(sandbox, "bin/curl"), "--output", output],
        ...["--write-out", "%{http_code} %{redirect_url}", "--url", url],
      ],
      {
        env: { SIMULATOR: "1", PATH: `${join(sandbox, "bin")}:/usr/bin:/bin` },
        stdio: ["ignore", "pipe", "ignore"],
      },
    );
    const [status = "", location = ""] = (await script.stdout.text()).split(" ");
    if ((await script.exited) !== 0) return { kind: "disconnect" };
    const body = readFileSync(output);
    return {
      kind: "response",
      status: Number(status),
      body,
      ...(location === "" ? {} : { location }),
    };
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
