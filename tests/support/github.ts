import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import { createServer as createSecureServer } from "node:https";
import { connect, type AddressInfo, type Server, type Socket } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

export type Answer =
  | { kind: "response"; status: number; body?: Uint8Array; location?: string }
  | { kind: "disconnect" }
  | { kind: "hang"; partial?: Uint8Array };

export type RecordedRequest = {
  method: string;
  url: string;
  headers: ReadonlyMap<string, string>;
};

export type Respond = (request: RecordedRequest) => Answer | Promise<Answer>;

export type FakeGithub = {
  environment: { HTTPS_PROXY: string; NODE_EXTRA_CA_CERTS: string };
  requests: RecordedRequest[];
  tunnels: string[];
  stop: () => void;
};

export async function startFakeGithub(respond: Respond): Promise<FakeGithub> {
  const folder = mkdtempSync(join(tmpdir(), "dper-stack-github-"));
  const certificate = createCertificate(folder);
  const requests: RecordedRequest[] = [];
  const tunnels: string[] = [];
  const sockets = new Set<Socket>();

  const secure = createSecureServer(certificate, (request, response) => {
    const recorded = describe(request);
    requests.push(recorded);
    void answer(recorded, respond, response);
  });
  const securePort = await listen(secure);

  const proxy = createServer((_, response) => {
    response.writeHead(405).end();
  });
  proxy.on("connect", (request: IncomingMessage, client: Socket) => {
    tunnels.push(request.url ?? "");
    const upstream = connect(securePort, "127.0.0.1", () => {
      client.write("HTTP/1.1 200 Connection Established\r\n\r\n");
      upstream.pipe(client);
      client.pipe(upstream);
    });
    for (const [socket, other] of [
      [client, upstream],
      [upstream, client],
    ] as const) {
      sockets.add(socket);
      socket.on("error", () => other.destroy());
      socket.on("close", () => {
        sockets.delete(socket);
        other.destroy();
      });
    }
  });
  const proxyPort = await listen(proxy);

  return {
    environment: {
      HTTPS_PROXY: `http://127.0.0.1:${String(proxyPort)}`,
      NODE_EXTRA_CA_CERTS: join(folder, "ca.pem"),
    },
    requests,
    tunnels,
    stop: () => {
      proxy.close();
      secure.close();
      for (const socket of sockets) socket.destroy();
      rmSync(folder, { recursive: true, force: true });
    },
  };
}

async function answer(
  request: RecordedRequest,
  respond: Respond,
  response: ServerResponse,
): Promise<void> {
  const result = await respond(request);
  if (result.kind === "hang") {
    const { partial } = result;
    if (partial !== undefined) {
      response.writeHead(200, { "Content-Length": partial.length * 2 });
      response.write(partial);
    }
    return;
  }
  if (result.kind === "disconnect") {
    response.socket?.destroy();
    return;
  }
  const { status, body = new Uint8Array(), location } = result;
  response.writeHead(status, {
    "Content-Length": body.length,
    ...(location === undefined ? {} : { Location: location }),
  });
  response.end(body);
}

function describe(request: IncomingMessage): RecordedRequest {
  const headers = new Map<string, string>();
  for (const [name, value] of Object.entries(request.headers)) {
    if (value !== undefined) headers.set(name, Array.isArray(value) ? value.join(", ") : value);
  }
  return {
    method: request.method ?? "",
    url: `https://${headers.get("host") ?? ""}${request.url ?? ""}`,
    headers,
  };
}

async function listen(server: Server): Promise<number> {
  const { promise, resolve, reject } = Promise.withResolvers<undefined>();
  server.once("error", reject);
  server.listen(0, "127.0.0.1", () => {
    resolve(undefined);
  });
  await promise;
  const address: AddressInfo | string | null = server.address();
  if (address === null || typeof address === "string") throw new Error("el simulador no escucha");
  return address.port;
}

function createCertificate(folder: string): { key: string; cert: string } {
  const path = (name: string): string => join(folder, name);
  const newKey = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"];
  openssl([
    ...["req", "-x509", ...newKey, "-days", "2", "-subj", "/CN=CA de prueba"],
    ...["-keyout", path("ca.key"), "-out", path("ca.pem")],
  ]);
  openssl([
    ...["req", ...newKey, "-subj", "/CN=github.com"],
    ...["-keyout", path("server.key"), "-out", path("server.csr")],
  ]);
  writeFileSync(
    path("names.cnf"),
    "subjectAltName=DNS:github.com,DNS:*.github.com,DNS:*.githubusercontent.com\n",
  );
  openssl([
    ...["x509", "-req", "-in", path("server.csr"), "-days", "2", "-CAcreateserial"],
    ...["-CA", path("ca.pem"), "-CAkey", path("ca.key")],
    ...["-extfile", path("names.cnf"), "-out", path("server.pem")],
  ]);
  return {
    key: readFileSync(path("server.key"), "utf8"),
    cert: readFileSync(path("server.pem"), "utf8"),
  };
}

function openssl(args: string[]): void {
  const run = Bun.spawnSync(["openssl", ...args], { stdio: ["ignore", "ignore", "pipe"] });
  if (!run.success) throw new Error(`openssl falló: ${run.stderr.toString()}`);
}
