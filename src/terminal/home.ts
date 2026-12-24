import BRAIN from "../../assets/brain.txt" with { type: "text" };
import SMALL_BRAIN from "../../assets/brain-small.txt" with { type: "text" };
import { Cancelled } from "../failure.ts";
import { MOVE_HELP, describeNewer } from "../messages.ts";
import { printError } from "../output.ts";
import { formatVersion, type Version } from "../update.ts";
import { Keyboard } from "./keyboard.ts";
import {
  BEGIN_FRAME,
  BOLD,
  CLEAR_BELOW,
  CLEAR_REST_OF_LINE,
  END_FRAME,
  ENTER_FULL_SCREEN,
  HIDE_CURSOR,
  LEAVE_FULL_SCREEN,
  RESET,
  SHOW_CURSOR,
  colorsEnabled,
  crop,
  foreground,
  moveToRow,
  terminalSize,
} from "./screen.ts";

export type MainChoice =
  "update" | "updateSkills" | "installAll" | "chooseSkills" | "removeSkills" | "exit";

export type Checks = {
  newer: Promise<Version | undefined>;
  outdated: Promise<number> | undefined;
};

type Rgb = readonly [red: number, green: number, blue: number];
type Palette = "none" | "indexed" | "true";
type Option = { choice: MainChoice; label: string };
type Drawing = { lines: readonly string[]; width: number };

const LARGE = readDrawing(BRAIN);
const SMALL = readDrawing(SMALL_BRAIN);
const GAP = 3;
const MENU_WIDTH = 48;
const TITLE = "DPER STACK";
const QUESTION = "¿Qué quieres hacer?";

const VIOLET_TO_PINK: readonly [Rgb, Rgb, Rgb] = [
  [255, 0, 255],
  [138, 60, 255],
  [255, 105, 180],
];
const HIGHLIGHT = VIOLET_TO_PINK[2];
const TYPING_MS = 120;
const BLINK_MS = 500;
const FRAME_MS = 80;
const CYCLE_MS = 4000;

export async function mainMenu(checks: Checks): Promise<MainChoice> {
  const option = await chooseOnFullScreen(checks);
  if (option === undefined) throw new Cancelled();
  printError(`> ${QUESTION} ${option.label}\n`);
  return option.choice;
}

async function chooseOnFullScreen(checks: Checks): Promise<Option | undefined> {
  using keyboard = new Keyboard();
  printError(ENTER_FULL_SCREEN + HIDE_CURSOR);
  try {
    return await choose(keyboard, checks);
  } finally {
    printError(RESET + SHOW_CURSOR + LEAVE_FULL_SCREEN);
  }
}

async function choose(keyboard: Keyboard, checks: Checks): Promise<Option | undefined> {
  const palette = detectPalette();
  const started = performance.now();
  const newer = track(checks.newer);
  const outdated = track(checks.outdated ?? Promise.resolve(0));
  let selected: MainChoice = "installAll";
  for (;;) {
    const isWaiting = newer.isPending || outdated.isPending;
    const options = listOptions(newer.value, outdated.value ?? 0, checks.outdated !== undefined);
    const elapsed = performance.now() - started;
    draw({ options, selected, newer: newer.value, palette, elapsed });
    const key = await keyboard.poll(palette !== "none" || isWaiting ? FRAME_MS : undefined);
    if (key === undefined) continue;
    const position = options.findIndex(({ choice }) => choice === selected);
    const move = (offset: number): MainChoice =>
      options[(position + offset + options.length) % options.length]?.choice ?? selected;
    if (key.name === "up") selected = move(-1);
    else if (key.name === "down") selected = move(1);
    else if (key.name === "enter") return options[position];
    else if (key.name === "escape" || (key.control && key.name === "c")) return undefined;
  }
}

type Tracked<T> = { isPending: boolean; value: T | undefined };

function track<T>(work: Promise<T>): Tracked<T> {
  const tracked: Tracked<T> = { isPending: true, value: undefined };
  void work.then((value) => {
    tracked.value = value;
    tracked.isPending = false;
  });
  return tracked;
}

function listOptions(newer: Version | undefined, outdated: number, canRemove: boolean): Option[] {
  const options: Option[] = [];
  if (newer !== undefined) {
    options.push({ choice: "update", label: `Actualizar a ${formatVersion(newer)}` });
  }
  if (outdated > 0) {
    options.push({ choice: "updateSkills", label: `Actualizar skills (${String(outdated)})` });
  }
  options.push({ choice: "installAll", label: "Instalar todas" });
  options.push({ choice: "chooseSkills", label: "Elegir skills" });
  if (canRemove) options.push({ choice: "removeSkills", label: "Eliminar skills" });
  options.push({ choice: "exit", label: "Salir" });
  return options;
}

type Scene = {
  options: readonly Option[];
  selected: MainChoice;
  newer: Version | undefined;
  palette: Palette;
  elapsed: number;
};

type MenuArea = { left: number; columns: number; rows: number; isCentered: boolean };

type Layout = { brain: Drawing; margin: number; top: number; area: MenuArea };

function fitLayout({ options, newer }: Scene): Layout {
  const { columns, rows } = terminalSize();
  const blankRow = newer === undefined ? 1 : 0;
  const top = LARGE.lines.length + blankRow;
  if (columns >= LARGE.width && rows >= top + options.length + 4) {
    return {
      brain: LARGE,
      margin: Math.floor((columns - LARGE.width) / 2),
      top,
      area: { left: 0, columns, rows: rows - top, isCentered: true },
    };
  }
  const left = SMALL.width + GAP;
  if (columns >= left + MENU_WIDTH && rows >= SMALL.lines.length) {
    const area = { left, columns: columns - left, rows, isCentered: false };
    return { brain: SMALL, margin: 0, top: 0, area };
  }
  const area = { left: 0, columns, rows, isCentered: true };
  return { brain: { lines: [], width: 0 }, margin: 0, top: 0, area };
}

function draw(scene: Scene): void {
  const { brain, margin, top, area } = fitLayout(scene);
  const menu = menuLines(scene, area);
  const total = Math.max(brain.lines.length, top + menu.length);
  let frame = BEGIN_FRAME;
  for (let y = 0; y < total; y++) {
    frame += moveToRow(y);
    const line = brain.lines[y] ?? "";
    if (line !== "") frame += " ".repeat(margin) + paintGradient(line, 0, y, scene);
    const text = menu[y - top];
    if (text !== undefined) frame += " ".repeat(Math.max(area.left - line.length, 0)) + text;
    frame += CLEAR_REST_OF_LINE;
  }
  if (total < terminalSize().rows) frame += moveToRow(total) + CLEAR_BELOW;
  printError(frame + END_FRAME);
}

function menuLines(scene: Scene, area: MenuArea): string[] {
  const { options, selected, newer, palette } = scene;
  const titleFits = !area.isCentered || area.rows >= options.length + 4;
  const visible = Math.min(Math.max(area.rows - (titleFits ? 4 : 2), 1), options.length);
  const position = options.findIndex(({ choice }) => choice === selected);
  const first = Math.min(Math.max(position - Math.floor(visible / 2), 0), options.length - visible);
  const last = first + visible - 1;
  const marginFor = (width: number): number =>
    area.isCentered ? Math.floor(Math.max(area.columns - width, 0) / 2) : 0;

  const lines: string[] = [];
  if (titleFits) {
    const margin = marginFor(TITLE.length);
    const title = paintGradient(typedTitle(scene), area.left + margin, 0, scene);
    lines.push(" ".repeat(margin) + BOLD + title + RESET);
    const notice = newer === undefined ? "" : crop(describeNewer(newer), area.columns);
    lines.push(
      notice === "" ? "" : highlight(" ".repeat(marginFor([...notice].length)) + notice, palette),
    );
  }
  lines.push(QUESTION);
  for (const [index, { choice, label }] of options.entries()) {
    if (index < first || index > last) continue;
    if (choice === selected) lines.push(highlight(`> ${label}`, palette));
    else if (index === first && first > 0) lines.push(`^ ${label}`);
    else if (index === last && last + 1 < options.length) lines.push(`v ${label}`);
    else lines.push(`  ${label}`);
  }
  lines.push(crop(`[${MOVE_HELP}]`, area.columns));
  return lines;
}

function typedTitle({ palette, elapsed }: Scene): string {
  if (palette === "none") return TITLE;
  const letters = Math.floor(elapsed / TYPING_MS);
  const isBlinkOn = Math.floor(elapsed / BLINK_MS) % 2 === 0;
  return TITLE.slice(0, letters) + (letters < TITLE.length || isBlinkOn ? "_" : "");
}

function highlight(text: string, palette: Palette): string {
  return `${paint(HIGHLIGHT, palette)}${text}${RESET}`;
}

function paintGradient(text: string, left: number, y: number, { palette, elapsed }: Scene): string {
  if (palette === "none") return text;
  let painted = "";
  let current = "";
  for (const [x, letter] of [...text].entries()) {
    const color = paint(gradient(left + x, y, elapsed), palette);
    if (letter !== " " && color !== current) {
      painted += color;
      current = color;
    }
    painted += letter;
  }
  return painted + RESET;
}

function gradient(x: number, y: number, elapsed: number): Rgb {
  const time = elapsed / CYCLE_MS;
  const wave = 0.08 * Math.sin(y * 0.7 + time * 2 * Math.PI);
  const turns = x / 60 + y / 30 + wave - time;
  const position = (turns - Math.floor(turns)) * VIOLET_TO_PINK.length;
  const index = Math.floor(position) % VIOLET_TO_PINK.length;
  const from = VIOLET_TO_PINK[index] ?? VIOLET_TO_PINK[0];
  const to = VIOLET_TO_PINK[index + 1] ?? VIOLET_TO_PINK[0];
  const mix = (a: number, b: number): number =>
    Math.round(a + (b - a) * (position - Math.floor(position)));
  return [mix(from[0], to[0]), mix(from[1], to[1]), mix(from[2], to[2])];
}

function detectPalette(): Palette {
  if (!colorsEnabled()) return "none";
  return ["truecolor", "24bit"].includes(process.env["COLORTERM"] ?? "") ? "true" : "indexed";
}

function paint(color: Rgb, palette: Palette): string {
  switch (palette) {
    case "none":
      return "";
    case "true":
      return foreground(color);
    case "indexed": {
      const [red, green, blue] = color;
      return foreground(16 + 36 * colorLevel(red) + 6 * colorLevel(green) + colorLevel(blue));
    }
  }
}

function colorLevel(value: number): number {
  if (value < 48) return 0;
  return value < 115 ? 1 : Math.floor((value - 35) / 40);
}

function readDrawing(text: string): Drawing {
  const lines = text.replace(/\n$/, "").split("\n");
  return { lines, width: Math.max(...lines.map((line) => line.length)) };
}
