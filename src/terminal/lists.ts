import { Cancelled } from "../failure.ts";
import { MARK_HELP, MOVE_HELP } from "../messages.ts";
import { printError } from "../output.ts";
import { Keyboard } from "./keyboard.ts";
import type { Key } from "./keys.ts";
import {
  CLEAR_LINE,
  CLEAR_REST_OF_LINE,
  DEFAULT_COLOR,
  DISABLE_PASTE,
  ENABLE_PASTE,
  HIDE_CURSOR,
  SHOW_CURSOR,
  colorsEnabled,
  foreground,
  moveRows,
  terminalSize,
} from "./screen.ts";

export type ListOption<T> = { value: T; label: string };

export type MarkSettings<T> = {
  marked: boolean;
  emptyMessage: string;
  summary?: (values: T[]) => string;
};

type Segment = { text: string; color?: number };
type Line = readonly Segment[];

const GREEN = 10;
const CYAN = 14;
const RED = 9;
const MAX_VISIBLE = 15;

export async function chooseOne<T>(
  question: string,
  options: readonly ListOption<T>[],
): Promise<T> {
  using list = new List(question, options, MAX_VISIBLE);
  for (;;) {
    list.draw(list.lines(MOVE_HELP));
    const option = options[list.cursor];
    if ((await list.nextAction()) !== "submit" || option === undefined) continue;
    list.answer(option.label);
    return option.value;
  }
}

export async function chooseMany<T>(
  question: string,
  options: readonly ListOption<T>[],
  { marked, emptyMessage, summary }: MarkSettings<T>,
): Promise<T[]> {
  using list = new List(question, options, visibleOptions(question, emptyMessage));
  const checked = new Set(marked ? options : []);
  let isEmpty = false;
  for (;;) {
    const error: Line[] = isEmpty
      ? [[{ text: "#", color: RED }, { text: " " }, { text: emptyMessage, color: RED }]]
      : [];
    list.draw([...error, ...list.lines(MARK_HELP, checked)]);
    const action = await list.nextAction();
    if (action === "toggle") {
      const option = options[list.cursor];
      if (option !== undefined && !checked.delete(option)) checked.add(option);
    } else if (action === "all") {
      for (const option of options) checked.add(option);
    } else if (action === "none") {
      checked.clear();
    } else if (action === "submit") {
      const chosen = options.filter((option) => checked.has(option));
      isEmpty = chosen.length === 0;
      if (isEmpty) continue;
      const values = chosen.map(({ value }) => value);
      list.answer(summary?.(values) ?? chosen.map(({ label }) => label).join(", "));
      return values;
    }
  }
}

function visibleOptions(question: string, emptyMessage: string): number {
  const { columns, rows } = terminalSize();
  const others = [question, MARK_HELP, emptyMessage]
    .map((text) => Math.ceil(([...text].length + 3) / columns))
    .reduce((total, lines) => total + lines, 0);
  return Math.min(Math.max(rows - others, 1), MAX_VISIBLE);
}

type Action = "submit" | "toggle" | "all" | "none" | "moved";

class List<T> implements Disposable {
  cursor = 0;
  readonly #question: string;
  readonly #options: readonly ListOption<T>[];
  readonly #pageSize: number;
  readonly #keyboard = new Keyboard();
  readonly #frames = new FrameWriter();

  constructor(question: string, options: readonly ListOption<T>[], pageSize: number) {
    this.#question = question;
    this.#options = options;
    this.#pageSize = pageSize;
    printError(ENABLE_PASTE);
  }

  [Symbol.dispose](): void {
    this.#frames.close();
    printError(DISABLE_PASTE);
    this.#keyboard[Symbol.dispose]();
  }

  draw(lines: readonly Line[]): void {
    this.#frames.draw(lines, false);
  }

  answer(text: string): void {
    this.#frames.draw([[{ text: `> ${this.#question} ` }, { text, color: CYAN }]], true);
  }

  async nextAction(): Promise<Action> {
    for (;;) {
      const key = await this.#keyboard.read();
      if (key.name === "enter" || isControl(key, "j")) return "submit";
      if (key.name === "escape" || isControl(key, "g") || isControl(key, "d")) {
        this.#frames.draw([[{ text: `${this.#question} <cancelado>` }]], true);
        throw new Cancelled();
      }
      if (isControl(key, "c")) throw new Cancelled();
      if (this.#move(key)) return "moved";
      if (key.modified) continue;
      if (key.name === " ") return "toggle";
      if (key.name === "right") return "all";
      if (key.name === "left") return "none";
    }
  }

  lines(help: string, checked?: ReadonlySet<ListOption<T>>): Line[] {
    const { start, end } = this.#page();
    const options = this.#options.slice(start, end).map((option, index): Line => {
      const position = start + index;
      const isCurrent = position === this.cursor;
      const highlight = isCurrent ? { color: CYAN } : {};
      const mark = { text: scrollMark(position, start, end, this.#options.length), ...highlight };
      const label = { text: option.label, ...highlight };
      if (checked === undefined)
        return [isCurrent ? { ...mark, text: ">" } : mark, { text: " " }, label];
      const isChecked = checked.has(option);
      const box = {
        text: isChecked ? "[x]" : "[ ]",
        ...(isChecked ? { color: GREEN } : {}),
        ...highlight,
      };
      return [isCurrent ? { ...mark, text: ">" } : mark, { text: " " }, box, { text: " " }, label];
    });
    return [[{ text: `${this.#question} ` }], ...options, [{ text: `[${help}]`, color: CYAN }]];
  }

  #page(): { start: number; end: number } {
    const total = this.#options.length;
    const size = Math.min(this.#pageSize, total);
    const half = Math.floor(size / 2);
    const start = Math.min(Math.max(this.cursor - half, 0), total - size);
    return { start, end: start + size };
  }

  #move(key: Key): boolean {
    const total = this.#options.length;
    const previous = this.cursor;
    if ((key.name === "up" && !key.modified) || isControl(key, "p")) {
      this.cursor = (previous + total - 1) % total;
    } else if ((key.name === "down" && !key.modified) || isControl(key, "n")) {
      this.cursor = (previous + 1) % total;
    } else if (key.name === "pageUp") {
      this.cursor = Math.max(previous - this.#pageSize, 0);
    } else if (key.name === "pageDown") {
      this.cursor = Math.min(previous + this.#pageSize, total - 1);
    } else if (key.name === "home") {
      this.cursor = 0;
    } else if (key.name === "end") {
      this.cursor = total - 1;
    }
    return this.cursor !== previous;
  }
}

function scrollMark(position: number, start: number, end: number, total: number): string {
  if (position === start && start > 0) return "^";
  if (position === end - 1 && end < total) return "v";
  return " ";
}

function isControl(key: Key, letter: string): boolean {
  return key.control && key.name === letter;
}

class FrameWriter {
  readonly #usesColor = colorsEnabled();
  #previous: Line[] = [];
  #row = 0;

  draw(lines: readonly Line[], isLast: boolean): void {
    const { columns } = terminalSize();
    const previous = this.#previous.flatMap((line) => wrap(line, columns));
    const current = lines.flatMap((line) => wrap(line, columns));
    const total = Math.max(previous.length, current.length);
    let output = HIDE_CURSOR + this.#moveTo(0);
    for (let index = 0; index < total; index++) {
      const [before, after] = [previous[index], current[index]];
      if (after === undefined) output += CLEAR_LINE;
      else if (before === undefined) output += this.#paint(after);
      else if (this.#paint(before) !== this.#paint(after)) {
        output += this.#paint(after) + CLEAR_REST_OF_LINE;
      }
      output += "\r";
      if (index + 1 < total || isLast) {
        output += "\n";
        this.#row++;
      }
    }
    printError(output + SHOW_CURSOR);
    this.#previous = current;
  }

  close(): void {
    const { columns } = terminalSize();
    const height = this.#previous.flatMap((line) => wrap(line, columns)).length;
    printError(this.#moveTo(height) + SHOW_CURSOR);
  }

  #moveTo(row: number): string {
    const movement = moveRows(row - this.#row);
    this.#row = row;
    return movement;
  }

  #paint(line: Line): string {
    return line
      .map(({ text, color }) =>
        color === undefined || !this.#usesColor
          ? text
          : `${foreground(color)}${text}${DEFAULT_COLOR}`,
      )
      .join("");
  }
}

const graphemes = new Intl.Segmenter("es", { granularity: "grapheme" });

function wrap(line: Line, columns: number): Line[] {
  const rows: Segment[][] = [[]];
  let width = 0;
  for (const { text, ...style } of line) {
    let written = "";
    for (const { segment } of graphemes.segment(text)) {
      const size = Bun.stringWidth(segment);
      if (width + size > columns) {
        rows.at(-1)?.push({ text: written, ...style });
        rows.push([]);
        written = "";
        width = 0;
      }
      written += segment;
      width += size;
    }
    rows.at(-1)?.push({ text: written, ...style });
  }
  return rows;
}
