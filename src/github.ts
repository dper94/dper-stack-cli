import { Cancelled } from "./failure.ts";

export type GithubProblem =
  { kind: "unreachable"; detail: string } | { kind: "rejected"; status: number };

export type GithubUrl = `https://github.com/dper94/${string}`;

export class GithubError extends Error {
  readonly problem: GithubProblem;

  constructor(problem: GithubProblem) {
    super(problem.kind);
    this.problem = problem;
  }
}

const IDLE_LIMIT_MS = 30_000;
const QUERY_LIMIT_MS = 15_000;
const MAX_REDIRECTS = 5;
const MAX_DOWNLOAD_BYTES = 512 * 1024 * 1024;

export async function download(url: GithubUrl, signal: AbortSignal): Promise<Uint8Array> {
  return await connect(signal, IDLE_LIMIT_MS, async (limit) => {
    let response = await request(new URL(url), limit.signal);
    for (let followed = 0; isRedirect(response.status); followed++) {
      if (followed === MAX_REDIRECTS) throw unreachable("demasiadas redirecciones");
      const target = redirection(response, url);
      if (target === undefined) break;
      limit.restart();
      response = await request(target, limit.signal);
    }
    if (!response.ok) throw new GithubError({ kind: "rejected", status: response.status });
    return await readBody(response, limit);
  });
}

export async function redirectTarget(
  url: GithubUrl,
  signal: AbortSignal,
): Promise<string | undefined> {
  return await connect(signal, QUERY_LIMIT_MS, async (limit) => {
    const response = await request(new URL(url), limit.signal);
    await response.body?.cancel();
    if (isRedirect(response.status)) return redirection(response, url)?.href;
    if (!response.ok) throw new GithubError({ kind: "rejected", status: response.status });
    return undefined;
  });
}

type TimeLimit = { signal: AbortSignal; restart: () => void };

async function connect<T>(
  signal: AbortSignal,
  limitMs: number,
  work: (limit: TimeLimit) => Promise<T>,
): Promise<T> {
  const expired = new AbortController();
  const expire = (): void => {
    expired.abort();
  };
  let timer = setTimeout(expire, limitMs);
  const limit = {
    signal: AbortSignal.any([signal, expired.signal]),
    restart: () => {
      clearTimeout(timer);
      timer = setTimeout(expire, limitMs);
    },
  };
  try {
    return await work(limit);
  } catch (error) {
    if (signal.aborted) throw new Cancelled();
    if (error instanceof GithubError) throw error;
    if (expired.signal.aborted) {
      throw unreachable(`GitHub no respondió en ${String(limitMs / 1000)} segundos`);
    }
    throw unreachable(describeConnectionError(error));
  } finally {
    clearTimeout(timer);
  }
}

async function request(url: URL, signal: AbortSignal): Promise<Response> {
  return await fetch(url, {
    signal,
    redirect: "manual",
    decompress: false,
    headers: { "Accept-Encoding": "identity", "User-Agent": "dper-stack" },
    tls: { rejectUnauthorized: true },
  });
}

async function readBody(response: Response, limit: TimeLimit): Promise<Uint8Array> {
  const chunks: Uint8Array[] = [];
  let size = 0;
  const body: AsyncIterable<Uint8Array> | null = response.body;
  for await (const chunk of body ?? []) {
    limit.restart();
    size += chunk.length;
    if (size > MAX_DOWNLOAD_BYTES) throw unreachable("la respuesta es demasiado grande");
    chunks.push(chunk);
  }
  const expected = response.headers.get("content-length");
  if (expected !== null && Number(expected) !== size) {
    throw unreachable("la conexión se cortó antes de terminar la descarga");
  }
  return Buffer.concat(chunks);
}

function isRedirect(status: number): boolean {
  return status >= 300 && status < 400;
}

function redirection(response: Response, base: string): URL | undefined {
  const location = response.headers.get("location");
  if (location === null) return undefined;
  const target = URL.parse(location, base);
  if (target === null || !isTrusted(target)) {
    throw unreachable("GitHub redirigió la descarga a una dirección no permitida");
  }
  return target;
}

function isTrusted(url: URL): boolean {
  const { hostname } = url;
  return (
    url.protocol === "https:" &&
    url.port === "" &&
    url.username === "" &&
    url.password === "" &&
    (hostname === "github.com" ||
      hostname.endsWith(".github.com") ||
      hostname.endsWith(".githubusercontent.com"))
  );
}

function unreachable(detail: string): GithubError {
  return new GithubError({ kind: "unreachable", detail });
}

const CONNECTION_ERRORS = new Map([
  ["ENOTFOUND", "no se encontró el servidor"],
  ["EAI_AGAIN", "no se encontró el servidor"],
  ["ECONNREFUSED", "el servidor o el proxy rechazó la conexión"],
  ["ConnectionRefused", "el servidor o el proxy rechazó la conexión"],
  ["ECONNRESET", "la conexión se cortó"],
  ["ConnectionClosed", "la conexión se cortó"],
  ["ETIMEDOUT", "se agotó el tiempo de espera"],
  ["ENETUNREACH", "no hay conexión de red"],
  ["EHOSTUNREACH", "no hay conexión con el servidor"],
  ["ERR_PROXY_TUNNEL", "el proxy no permitió la conexión"],
]);

function describeConnectionError(error: unknown): string {
  if (!(error instanceof Error)) return "error desconocido";
  const code = "code" in error && typeof error.code === "string" ? error.code : "";
  const known = CONNECTION_ERRORS.get(code);
  if (known !== undefined) return `${known} (${code})`;
  if (/CERT|SIGNATURE|TLS|SSL|ISSUER/i.test(code)) {
    return `el certificado del servidor no es válido (${code})`;
  }
  return code === "" ? error.message : `${error.message} (${code})`;
}
