export type Key = { name: string; control: boolean; modified: boolean };

type Parsed = { keys: Key[]; rest: string };

const ESCAPE = "\x1b";
const PASTE_START = "\x1b[200~";
const PASTE_END = "\x1b[201~";
const SEQUENCE = /^\x1b(?:\[(?<parameters>[0-9;]*)|O)(?<final>[A-Za-z~])/;
const INCOMPLETE = /^\x1b(?:\[[0-9;]*|O)$/;

const LETTERS = new Map([
  ["A", "up"],
  ["B", "down"],
  ["C", "right"],
  ["D", "left"],
  ["H", "home"],
  ["F", "end"],
]);

const NUMBERS = new Map([
  ["1", "home"],
  ["7", "home"],
  ["4", "end"],
  ["8", "end"],
  ["5", "pageUp"],
  ["6", "pageDown"],
]);

export function parseKeys(input: string): Parsed {
  const keys: Key[] = [];
  let rest = input;
  while (rest !== "") {
    if (rest.startsWith(PASTE_START)) {
      const end = rest.indexOf(PASTE_END);
      if (end === -1) break;
      const pasted = rest.slice(PASTE_START.length, end);
      keys.push(
        ...[...pasted].filter((letter) => !/[\r\n]/.test(letter)).map((letter) => plain(letter)),
      );
      rest = rest.slice(end + PASTE_END.length);
      continue;
    }
    if (INCOMPLETE.test(rest)) break;
    const sequence = SEQUENCE.exec(rest);
    if (sequence !== null) {
      const key = sequenceKey(sequence.groups?.["parameters"] ?? "", sequence.groups?.["final"]);
      if (key !== undefined) keys.push(key);
      rest = rest.slice(sequence[0].length);
      continue;
    }
    const [first = "", second = ""] = rest;
    if (first === ESCAPE) {
      keys.push(second === "" || second === ESCAPE ? plain("escape") : altered(second));
      rest = rest.slice(first.length + second.length);
      continue;
    }
    keys.push(letterKey(first));
    rest = rest.slice(first.length);
  }
  return { keys, rest };
}

function sequenceKey(parameters: string, final: string | undefined): Key | undefined {
  const [number = "", modifier = "1"] = parameters.split(";");
  const name = final === "~" ? NUMBERS.get(number) : LETTERS.get(final ?? "");
  return name === undefined ? undefined : { name, control: false, modified: modifier !== "1" };
}

function letterKey(letter: string): Key {
  if (letter === "\r") return plain("enter");
  const code = letter.charCodeAt(0);
  if (code >= 1 && code <= 26 && letter !== "\t") {
    return { name: String.fromCharCode(code + 96), control: true, modified: true };
  }
  return plain(letter);
}

function plain(name: string): Key {
  return { name, control: false, modified: false };
}

function altered(letter: string): Key {
  return { ...letterKey(letter), modified: true };
}
