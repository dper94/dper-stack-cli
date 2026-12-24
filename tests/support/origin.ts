import { gzipSync } from "node:zlib";

type OriginFile = { contents: string; executable: boolean };

const ROOT = "dper94-dper-stack-06f4617";
const BLOCK = 512;

export class Origin {
  readonly #files: ReadonlyMap<string, OriginFile>;
  readonly #links: readonly string[];

  constructor(files: Iterable<[string, OriginFile]> = [], links: readonly string[] = []) {
    this.#files = new Map(files);
    this.#links = links;
  }

  static of(files: ReadonlyMap<string, string>): Origin {
    return new Origin(
      [...files].map(([path, contents]) => [path, { contents, executable: false }]),
    );
  }

  static sample(): Origin {
    return new Origin()
      .file("README.md", "Mis skills")
      .file("notas/apuntes.md", "Esto no es una skill")
      .file("zeta/SKILL.md", "# Zeta\n")
      .file("alfa/SKILL.md", "# Alfa\nñandú\n")
      .file("alfa/references/guia.md", "Guía\r\n")
      .file("media/SKILL.md", "# Media\n")
      .executable("media/scripts/run.sh", "#!/bin/sh\necho hola\n");
  }

  file(path: string, contents: string): Origin {
    return new Origin([...this.#files, [path, { contents, executable: false }]], this.#links);
  }

  executable(path: string, contents: string): Origin {
    return new Origin([...this.#files, [path, { contents, executable: true }]], this.#links);
  }

  link(path: string): Origin {
    return new Origin(this.#files, [...this.#links, path]);
  }

  skill(name: string): Map<string, string> {
    const prefix = `${name}/`;
    return new Map(
      [...this.#files]
        .filter(([path]) => path.startsWith(prefix))
        .map(([path, { contents }]) => [path.slice(prefix.length), contents]),
    );
  }

  tarball(): Uint8Array {
    const comment = "52 comment=06f4617275c808d958b234fb58fd64bbaefef6ad\n";
    const entries = [
      entry("g", "pax_global_header", 0o666, comment),
      entry("5", `${ROOT}/`, 0o775),
      ...[...this.#files].map(([path, { contents, executable }]) =>
        entry("0", `${ROOT}/${path}`, executable ? 0o775 : 0o664, contents),
      ),
      ...this.#links.map((path) => entry("2", `${ROOT}/${path}`, 0o777)),
      Buffer.alloc(BLOCK * 2),
    ];
    return gzipSync(Buffer.concat(entries));
  }
}

function entry(type: string, path: string, mode: number, text = ""): Buffer {
  const contents = Buffer.from(text);
  const header = Buffer.alloc(BLOCK);
  const octal = (value: number, digits: number): string => value.toString(8).padStart(digits, "0");
  header.write(path, 0);
  header.write(octal(mode, 7), 100);
  header.write(octal(contents.length, 11), 124);
  header.write(" ".repeat(8), 148);
  header.write(type, 156);
  if (type === "2") header.write("/etc/passwd", 157);
  header.write("ustar\0", 257);
  header.write("00", 263);
  const sum = header.reduce((total, byte) => total + byte, 0);
  header.write(`${octal(sum, 6)}\0 `, 148);
  const padding = Buffer.alloc((BLOCK - (contents.length % BLOCK)) % BLOCK);
  return Buffer.concat([header, contents, padding]);
}
