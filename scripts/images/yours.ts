// Two pictures about changing your cloud: the three layers, and three windows one after another.
import { at, box, floor, group, led, line, n, onFront, picture, rect, width, write, type Look } from "./kit";
import { asked, branches, changed, chat, coming, pane, pushed, quiet, reacts, rows, sales, shop, shown, type Content } from "./windows";

const spot = (x: number, y: number, rx: number, ry: number) => {
  const [a, b] = at(x, y);
  return `<ellipse cx="${n(a)}" cy="${n(b)}" rx="${rx}" ry="${ry}" fill="url(#spot)"/>`;
};

const B = 700,
  T = 150;
const row = (c: Look, list: readonly (readonly [string, Content])[], ahead = false) =>
  list.map(([name, inside], i) => pane(c, 20 + i * 228, 62, 0, name, inside, 1.62, ahead)).join("");
const people3 = [
  ["shop", shop],
  ["team chat", chat],
  ["orders", sales],
] as const;
const managing = [
  ["releases", rows("New version?", "Show Ana first.", "Live after a yes.")],
  ["access", rows("Who may do what?", "Ana: everything.", "Agent: the shop.")],
  ["scaling", rows("Getting busy?", "Add a server.", "Quiet? Remove it.")],
] as const;
const slab = (c: Look, h: number) => floor(c, 0, 0, B, T, h);
const blueSlab = (c: Look) =>
  slab(c, 26) +
  box(c, 0, 0, -26, B, T, 26, {
    front: c.blue,
    side: c.blueSide,
    top: c.name === "light" ? "#dfe8ff" : "#1f2c58",
    edge: c.blue,
    highlight: "",
  });
const base = (c: Look) =>
  slab(c, 62) +
  ["run code", "keep data", "connect machines"]
    .map((text, i) =>
      onFront(
        (i * B) / 3,
        T,
        0,
        (i ? rect(-0.5, 0, 1, 62, c.lo) : "") + led(c, 20, 32, true, 3.4) + write(text, 36, 38.5, 18.5, c.ink, "i6"),
      ),
    )
    .join("");
const posts = (c: Look, down: number) =>
  (
    [
      [8, T - 8],
      [B - 8, T - 8],
      [B - 8, 8],
    ] as const
  )
    .map(([x, y]) => {
      const [a, b] = at(x, y);
      return line(
        [
          [a, b],
          [a, b + down],
        ],
        c.blue,
        2,
        'stroke-dasharray="1 7" opacity=".7"',
      );
    })
    .join("");
const texts = [
  [["Your apps"], ["What people use."]],
  [
    ["Apps that manage", "your cloud"],
    ["They decide how it behaves.", "You can change every one."],
  ],
  [["A few primitives"], ["Small, and they stay put."]],
] as const;
export const layersTitle =
  "Three layers. At the bottom a few primitives: run code, keep data, connect machines. On top the apps people use: a shop, a team chat, orders. In between, dashed because they are still coming, the apps that manage the cloud itself: releases, access, scaling.";
const says = (c: Look, i: number, x: number, y: number, g: number) => {
  const [head, more] = texts[i]!;
  return (
    head
      .map((text, k) => write(text, x, y + g * k * 1.12, g, i === 1 ? (c.name === "light" ? c.blue : c.blueTop) : c.ink, "i6", -0.02))
      .join("") +
    more.map((text, k) => write(text, x, y + g * (1.25 + (head.length - 1) * 1.12 + k * 0.92), g * 0.68, quiet(c), "i4")).join("") +
    (i === 1 ? coming(c, x, y + g * 4.6, g * 0.66) : "")
  );
};
const stack = (c: Look, x: number, y: readonly [number, number, number], s: number, posts1: number, posts2: number) =>
  group(x, y[1], posts(c, posts2), s) +
  group(x, y[2], spot(350, 90, 460, 100) + base(c), s) +
  group(x, y[0], posts(c, posts1), s) +
  group(x, y[1], spot(350, 80, 520, 130) + blueSlab(c) + row(c, managing, true), s) +
  group(x, y[0], slab(c, 14) + row(c, people3), s);
export const layers = {
  wide: (c: Look) =>
    picture(
      c,
      1280,
      800,
      0,
      layersTitle,
      stack(c, 66, [152, 380, 578], 0.97, 205, 185) + says(c, 0, 900, 190, 31) + says(c, 1, 900, 380, 31) + says(c, 2, 900, 668, 31),
    ),
  narrow: (c: Look) => {
    const s = 0.78;
    return picture(
      c,
      720,
      1190,
      0,
      layersTitle,
      stack(c, 50, [230, 640, 980], s, 420, 370) +
        says(c, 0, 40, 62, 38) +
        write("Apps that manage your cloud", 40, 480, 38, c.name === "light" ? c.blue : c.blueTop, "i6", -0.02) +
        coming(c, 40, 520, 25, ["coming. Yours to change."]) +
        says(c, 2, 40, 880, 38),
    );
  },
};

/** The ground: machines side by side. */
const ground = (c: Look, b: number, t: number, names: readonly string[]) => {
  const one = b / names.length;
  return (
    floor(c, 0, 0, b, t, 46) +
    names
      .map((name, i) =>
        onFront(
          i * one,
          t,
          0,
          (i ? rect(-0.5, 0, 1, 46, c.lo) : "") +
            led(c, 18, 23, true, 3) +
            write(name, 32, 29, 17, c.ink, "i6") +
            [0, 1, 2].map((q) => rect(one - 74 + q * 21, 10, 17, 26, "url(#glass)", 2)).join(""),
        ),
      )
      .join("")
  );
};
const tag = (c: Look, x: number, y: number, z: number, text: string, size: number) => {
  const b = width(text, size, "i5") + size * 1.5,
    [a, d] = at(x, y, z);
  return (
    line([[a, d], at(x, y, z - 26)], c.blue, 1.5) +
    rect(a - b / 2, d - size * 1.9, b, size * 1.9, c.blue, size) +
    write(text, a - b / 2 + size * 0.75, d - size * 0.6, size, "#ffffff", "i5")
  );
};
const arrow = (c: Look, from: number, to: number, y: number) =>
  line([at(from, y), at(to, y)], c.blue, 3.2) + line([at(to - 9, y - 9), at(to, y), at(to - 9, y + 9)], c.blue, 3.2);
type Step = readonly [says: string, app: string, content: Content];
const H = 100;
const story = (title: string, three: readonly Step[]) => ({
  wide: (c: Look) =>
    picture(
      c,
      1280,
      540,
      0,
      title,
      group(
        104,
        238,
        ground(c, 985, 190, ["mini PC", "server", "server", "rack"]) +
          spot(500, 90, 520, 110) +
          arrow(c, 262, 366, 128) +
          arrow(c, 610, 714, 128) +
          three.map(([, name, content], i) => pane(c, 30 + i * 350, 112, 0, name, content, 1.82, true, H)).join("") +
          three.map(([text], i) => tag(c, 143 + i * 350, 115, 212, text, 21)).join(""),
        0.92,
      ) + coming(c, 1130, 52, 22),
    ),
  narrow: (c: Look) =>
    picture(
      c,
      720,
      1500,
      0,
      title,
      three
        .map(([text, name, content], i) =>
          group(
            88,
            336 + i * 482,
            ground(
              c,
              510,
              150,
              [
                ["mini PC", "server"],
                ["server", "rack"],
                ["mini PC", "rack"],
              ][i]!,
            ) +
              spot(250, 90, 260, 80) +
              pane(c, 76, 86, 0, name, content, 2.72, true, H) +
              tag(c, 250, 89, 300, text, 31),
            0.9,
          ),
        )
        .join("") + coming(c, 560, 44, 26),
    ),
});
export const changeTitle =
  "You tell your agent: from now on, show me every new version first. It adds two lines to releases.js, the app that handles every new version. It shows you the new guestbook. You say yes, and it goes live. Dashed, because this is still coming.";
export const change = story(changeTitle, [
  ["You say it", "your agent", asked],
  ["The app changes", "releases.js", changed],
  ["You say yes", "your agent", shown],
]);
export const codeTitle =
  "You push a commit. An app called push.js builds and tests it and makes a preview for the branch. On your team's own page every branch is listed: main is live, new-prices has a preview, dark-mode has a failing test. Dashed, because this is still coming.";
export const code = story(codeTitle, [
  ["You push", "shop", pushed],
  ["An app reacts", "push.js", reacts],
  ["Your team sees it", "our code", branches],
]);
