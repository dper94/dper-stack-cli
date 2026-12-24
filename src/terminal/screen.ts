export type Size = { columns: number; rows: number };

export type Color = number | readonly [red: number, green: number, blue: number];

export const HIDE_CURSOR = "\x1b[?25l";
export const SHOW_CURSOR = "\x1b[?25h";
export const RESET = "\x1b[0m";
export const DEFAULT_COLOR = "\x1b[39m";
export const BOLD = "\x1b[1m";
export const CLEAR_REST_OF_LINE = "\x1b[K";
export const CLEAR_LINE = "\x1b[2K";
export const CLEAR_BELOW = "\x1b[J";
export const ENTER_FULL_SCREEN = "\x1b[?1049h";
export const LEAVE_FULL_SCREEN = "\x1b[?1049l";
export const BEGIN_FRAME = "\x1b[?2026h";
export const END_FRAME = "\x1b[?2026l";
export const ENABLE_PASTE = "\x1b[?2004h";
export const DISABLE_PASTE = "\x1b[?2004l";

const UNKNOWN_SIZE: Size = { columns: 1000, rows: 1000 };

export function moveToRow(row: number): string {
  return `\x1b[${String(row + 1)};1H`;
}

export function moveRows(count: number): string {
  if (count === 0) return "";
  return count < 0 ? `\x1b[${String(-count)}A` : `\x1b[${String(count)}B`;
}

export function foreground(color: Color): string {
  return typeof color === "number"
    ? `\x1b[38;5;${String(color)}m`
    : `\x1b[38;2;${color.join(";")}m`;
}

export function terminalSize(): Size {
  const [columns, rows] = process.stderr.getWindowSize();
  return columns > 0 && rows > 0 ? { columns, rows } : UNKNOWN_SIZE;
}

export function colorsEnabled(): boolean {
  return (process.env["NO_COLOR"] ?? "") === "";
}

export function crop(text: string, columns: number): string {
  return [...text].slice(0, columns).join("");
}
