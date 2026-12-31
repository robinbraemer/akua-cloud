// Apps as windows, and what is in them. What does not exist yet is dashed.
import { at, box, dot, line, onFront, poly, rect, width, write, type Look } from "./kit";

export const quiet = (c: Look) => (c.name === "light" ? "#5f6977" : c.soft);
export const tint = (c: Look) => (c.name === "light" ? "#e3ebff" : "#24315c");
export const deep = (c: Look) => (c.name === "light" ? "#0f43bd" : "#a9c2ff");
export type Content = (c: Look) => string;

/** A window that stands upright, 126 wide, with a name one can read from afar. `s` scales it. */
export const WIDE = 126;
export const pane = (c: Look, x: number, y: number, z: number, name: string, content: Content, s: number, coming = false, h = 78) => {
  const b = WIDE;
  const face = onFront(
    x,
    y + 6,
    z + h * s,
    `<g transform="scale(${s})">${rect(0, 0, b, 21, c.blue, 0, coming ? 'opacity=".12"' : "")}${[0, 1, 2].map((i) => dot(8 + i * 6.2, 10.5, 1.8, coming ? c.blue : "#ffffff", 'opacity=".75"')).join("")}${write(name, 30, 14.8, 13, coming ? deep(c) : "#ffffff", "i6")}${content(c)}</g>`,
  );
  if (!coming)
    return box(c, x, y, z, b * s, 6, h * s, { front: c.card, side: c.blueSide, top: c.blueTop, edge: c.blue, highlight: "" }) + face;
  const edge = [at(x, y + 6, z), at(x + b * s, y + 6, z), at(x + b * s, y + 6, z + h * s), at(x, y + 6, z + h * s)];
  return poly(edge, c.card) + face + poly(edge, "none", c.blue, 2.2, 'stroke-dasharray="7 5"');
};
/** The one sign for everything that is not there yet. It is explained in the first picture. */
export const coming = (c: Look, x: number, y: number, size: number, rows: readonly string[] = ["coming"]) =>
  rect(x, y - size * 0.86, size * 1.7, size * 1.1, c.card, 4, `stroke="${c.blue}" stroke-width="1.8" stroke-dasharray="5 4"`) +
  rows.map((row, i) => write(row, x + size * 2.2, y + i * size * 1.3, size, quiet(c), "i5")).join("");

export const shop: Content = (c) =>
  [0, 1, 2]
    .map(
      (i) =>
        rect(8 + i * 38, 27, 34, 27, tint(c), 3) +
        dot(25 + i * 38, 40, 7.5, i === 1 ? c.blue : c.blueTop) +
        rect(8 + i * 38, 59, 24, 3.4, c.soft, 1.7) +
        rect(8 + i * 38, 66, 15, 3.4, c.faint, 1.7),
    )
    .join("");
export const chat: Content = (c) => rect(8, 27, 66, 12, tint(c), 6) + rect(44, 43, 74, 12, c.blue, 6) + rect(8, 59, 50, 12, tint(c), 6);
export const sales: Content = (c) =>
  [16, 26, 21, 34, 30, 42]
    .map((h, i) => rect(11 + i * 18, 71 - h, 13, h, i === 5 ? c.blue : c.blueTop, 1.5, i === 5 ? "" : 'opacity=".55"'))
    .join("");
const stroke = (c: Look, x: number, y: number, points: readonly (readonly [number, number])[], colour = c.blue) =>
  line(
    points.map(([a, b]) => [x + a, y + b] as const),
    colour,
    2,
  );
/** Who may do what. */
export const people: Content = (c) =>
  (["Ana", "Agent", "Others"] as const)
    .map((who, i) => {
      const y = 32 + i * 16.5,
        may = who !== "Others";
      return (
        dot(14, y, 4.8, may ? c.blueTop : c.faint) +
        write(who, 25, y + 4, 11, c.ink, "i5") +
        (may
          ? stroke(c, 110, y, [
              [-3.4, 0],
              [-0.8, 2.8],
              [4, -3.2],
            ])
          : stroke(
              c,
              110,
              y,
              [
                [-3.5, 0],
                [3.5, 0],
              ],
              c.lo,
            ))
      );
    })
    .join("");
/** Two machines, and a third one on its way. */
export const growing: Content = (c) =>
  [0, 1]
    .map(
      (i) =>
        rect(9 + i * 31, 31, 26, 38, tint(c), 3) + [0, 1, 2].map((k) => rect(13 + i * 31, 36 + k * 10.5, 18, 5, c.blueTop, 1.5)).join(""),
    )
    .join("") +
  rect(86, 31, 28, 38, "none", 3, `stroke="${c.blue}" stroke-width="1.6" stroke-dasharray="4 3"`) +
  stroke(c, 100, 50, [
    [-6, 0],
    [6, 0],
  ]) +
  stroke(c, 100, 50, [
    [0, -6],
    [0, 6],
  ]);

/** A question, the answer that counts, and one more. */
export const rows =
  (question: string, answer: string, more: string): Content =>
  (c) =>
    write(question, 8, 34, 9.6, c.soft, "i5") +
    rect(5, 40, 116, 15, tint(c), 3) +
    write(answer, 8, 51, 9.6, deep(c), "i6") +
    write(more, 8, 67.5, 9.6, c.ink, "i5");
const bubble = (c: Look, x: number, y: number, b: number, own: boolean, text: readonly string[]) =>
  rect(x, y, b, 8 + text.length * 11, own ? c.blue : tint(c), 6) +
  text.map((t, i) => write(t, x + 6, y + 13 + i * 11, 8.6, own ? "#ffffff" : c.ink, "i5")).join("");
export const asked: Content = (c) =>
  bubble(c, 12, 27, 109, true, ["From now on, show me", "every new version first."]) +
  bubble(c, 5, 62, 90, false, ["Done. I added two", "lines to releases.js."]);
export const changed: Content = (c) => {
  const added = (y: number, text: string) =>
    rect(5, y - 11, 116, 15.5, tint(c), 3) + write("+", 9, y, 9.6, deep(c), "m") + write(text, 20, y, 9, deep(c), "m");
  return (
    write("new version {", 9, 36, 9, c.soft, "m") +
    added(51, "preview") +
    added(67.5, "wait for a yes") +
    write("go live", 20, 82, 9, c.ink, "m") +
    write("}", 9, 93, 9, c.soft, "m")
  );
};
export const shown: Content = (c) =>
  rect(5, 27, 92, 48, tint(c), 6) +
  write("Here is the new one:", 11, 38, 8.1, c.ink, "i5") +
  rect(11, 43, 80, 27, c.card, 2.5, `stroke="${c.blue}" stroke-width=".8"`) +
  rect(11, 43, 80, 5, c.blue, 1) +
  dot(18, 55, 2.8, c.faint) +
  rect(24, 53.8, 38, 2.4, c.soft, 1) +
  dot(18, 63, 2.8, c.blueTop) +
  rect(24, 61.8, 52, 2.4, c.soft, 1) +
  rect(82, 78, 38, 16, c.blue, 7) +
  write("Yes.", 101 - width("Yes.", 9.6, "i6") / 2, 89.5, 9.6, "#ffffff", "i6");
export const pushed: Content = (c) =>
  line(
    [
      [15, 36],
      [15, 84],
    ],
    c.faint,
    1.6,
  ) +
  ["First version", "Free shipping", "Try new prices"]
    .map((text, i) => {
      const y = 35 + i * 24.5,
        last = i === 2;
      return (
        (last ? rect(5, y - 10, 116, 20, tint(c), 4) : "") +
        dot(15, y, 4, last ? c.blue : c.faint) +
        write(text, 26, y + 3.4, 9.8, last ? deep(c) : c.soft, last ? "i6" : "i5")
      );
    })
    .join("");
export const reacts: Content = (c) =>
  write("push {", 9, 36, 9, c.soft, "m") +
  ["build it", "test it", "show a preview"]
    .map((text, i) => rect(5, 41 + i * 15, 116, 13, tint(c), 3) + write(text, 14, 50.6 + i * 15, 9, deep(c), "m"))
    .join("") +
  write("}", 9, 94, 9, c.soft, "m");
export const branches: Content = (c) =>
  (
    [
      ["main", "live", true],
      ["new-prices", "preview", true],
      ["dark-mode", "test failed", false],
    ] as const
  )
    .map(([name, state, good], i) => {
      const y = 26 + i * 23.4;
      return (
        rect(5, y, 116, 20.4, i === 1 ? tint(c) : "none", 4, i === 1 ? "" : `stroke="${c.faint}" stroke-width=".6"`) +
        write(name, 11, y + 13.6, 9.2, c.ink, "i6") +
        write(state, 116 - width(state, 8.6, "i5"), y + 13.4, 8.6, good ? deep(c) : c.name === "light" ? "#b42318" : "#ff9d92", "i5")
      );
    })
    .join("");
