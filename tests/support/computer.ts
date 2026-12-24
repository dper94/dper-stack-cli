import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { Origin } from "./origin.ts";
import { Sandbox, runnableRelease, type Run } from "./sandbox.ts";

const REPOSITORY = resolve(import.meta.dir, "../..");
const INSTALLER_URL = "https://raw.githubusercontent.com/dper94/dper-stack-cli/main/install.sh";

export const INSTALLER = readFileSync(join(REPOSITORY, "install.sh"), "utf8");
export const README = readFileSync(join(REPOSITORY, "README.md"), "utf8");
export const SHELLS = ["dash", "bash"] as const;

export const INSTALL_COMMAND =
  README.split("\n").find(
    (line) => line.startsWith("curl ") && line.endsWith("/install.sh | sh"),
  ) ?? "";

export const UNINSTALL_COMMANDS = README.split("\n").filter((line) =>
  /^(rm ~\/\.local|sed -i )/.test(line),
);

export class Computer implements Disposable {
  readonly sandbox: Sandbox;
  readonly home: string;
  readonly folder: string;
  readonly program: string;
  readonly script: string;
  readonly path: string;

  private constructor(sandbox: Sandbox) {
    this.sandbox = sandbox;
    this.home = join(sandbox.root, "home");
    this.folder = join(this.home, ".local/bin");
    this.program = join(this.folder, "dper-stack");
    this.script = join(sandbox.root, "install.sh");
    this.path = `${join(sandbox.root, "bin")}:/usr/bin:/bin`;
  }

  static async create(task: string, shell: string): Promise<Computer> {
    const sandbox = await Sandbox.create(task, Origin.sample());
    const computer = new Computer(sandbox);
    sandbox.record(`# Intérprete: ${shell}`);
    writeFileSync(computer.script, INSTALLER);
    sandbox.addCommand("sh", `#!/bin/sh\nexec /usr/bin/${shell} "$@"\n`);
    sandbox.setAnswer(INSTALLER_URL, {
      kind: "response",
      status: 200,
      body: Buffer.from(INSTALLER),
    });
    sandbox.setRelease(runnableRelease("99.0.0"));
    return computer;
  }

  [Symbol.dispose](): void {
    this.sandbox[Symbol.dispose]();
  }

  get readyPath(): string {
    return `${this.folder}:${this.path}`;
  }

  get environment(): Record<string, string> {
    const { HTTPS_PROXY, NODE_EXTRA_CA_CERTS } = this.sandbox.github.environment;
    return {
      PATH: this.path,
      HOME: this.home,
      SHELL: "/bin/bash",
      HTTPS_PROXY,
      CURL_CA_BUNDLE: NODE_EXTRA_CA_CERTS,
    };
  }

  installOld(): void {
    mkdirSync(dirname(this.program), { recursive: true });
    writeFileSync(this.program, "#!/bin/sh\necho 'dper-stack 1.0.0'\n", { mode: 0o755 });
  }

  async sh(script: string, variables: Record<string, string> = {}): Promise<Run> {
    const child = Bun.spawn([join(this.sandbox.root, "bin/sh"), "-c", script], {
      cwd: this.sandbox.project,
      env: { ...this.environment, ...variables },
      stdio: ["ignore", "pipe", "pipe"],
    });
    const [stdout, stderr] = await Promise.all([child.stdout.text(), child.stderr.text()]);
    await child.exited;
    const run = { code: child.exitCode, stdout, stderr };
    this.sandbox.record(
      `$ ${script} ${JSON.stringify(variables)}\n${stdout}${stderr}[código ${String(run.code)}]\n`,
    );
    return run;
  }

  async install(variables: Record<string, string> = {}): Promise<Run> {
    return await this.sh(INSTALL_COMMAND, variables);
  }

  installedVersion(): string {
    return Bun.spawnSync([this.program, "--version"]).stdout.toString().trim();
  }

  leftovers(): string[] {
    if (!existsSync(this.folder)) return [];
    return readdirSync(this.folder).filter((name) => name.startsWith(".dper-stack-"));
  }
}
