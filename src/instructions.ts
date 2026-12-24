export const AGENTS_FILE = "AGENTS.md";
export const CLAUDE_FILE = "CLAUDE.md";
export const CLAUDE_IMPORT = "@AGENTS.md\n";

const DESCRIPTION = "## Descripción del proyecto";
const FENCES = ["```", "~~~"];

export function isOwn(text: string): boolean {
  return (
    splitLines(text)
      .find((line) => line.trim() !== "")
      ?.trimEnd() === DESCRIPTION
  );
}

export function haveSameRules(a: string, b: string): boolean {
  const [first, second] = [splitDescription(a), splitDescription(b)];
  return first.before === second.before && first.after === second.after;
}

export function merge(origin: string, installed: string): string {
  if (!isOwn(installed)) return origin;
  const kept = splitDescription(installed).description;
  if (kept === "") return origin;
  const { before, after } = splitDescription(origin);
  const section = after === "" ? kept : `${kept.trimEnd()}\n\n`;
  return `${before}${section}${after}`;
}

type Sections = { before: string; description: string; after: string };

function splitDescription(text: string): Sections {
  let start: number | undefined;
  let fence: string | undefined;
  let position = 0;
  for (const line of splitLines(text)) {
    const trimmed = line.trim();
    if (fence !== undefined) {
      if (trimmed.startsWith(fence)) fence = undefined;
    } else if (FENCES.some((mark) => trimmed.startsWith(mark))) {
      fence = trimmed.slice(0, 3);
    } else if (start !== undefined) {
      if (line.startsWith("# ") || line.startsWith("## ")) return cut(text, start, position);
    } else if (line.trimEnd() === DESCRIPTION) {
      start = position;
    }
    position += line.length;
  }
  return start === undefined ? cut(text, 0, 0) : cut(text, start, text.length);
}

function cut(text: string, start: number, end: number): Sections {
  return {
    before: text.slice(0, start),
    description: text.slice(start, end),
    after: text.slice(end),
  };
}

function splitLines(text: string): string[] {
  return text.match(/[^\n]*\n|[^\n]+$/g) ?? [];
}
