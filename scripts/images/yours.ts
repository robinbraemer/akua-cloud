// Two pictures about changing your cloud: the three layers, and three windows one after another.
import { at, box, floor, group, led, line, n, onFront, picture, rect, width, write, type Look } from "./kit";
import { asked, brief, changed, chat, pane, quiet, rows, sales, shop, shown, sign, TRIED, type Content, type Stage } from "./windows";

const spot = (x: number, y: number, rx: number, ry: number) => {
  const [a, b] = at(x, y);
  return `<ellipse cx="${n(a)}" cy="${n(b)}" rx="${rx}" ry="${ry}" fill="url(#spot)"/>`;
};

const B = 700,
  T = 150;
const row = (c: Look, list: readonly (readonly [string, Content, Stage?])[], size = 13) =>
  list.map(([name, inside, stage], i) => pane(c, 20 + i * 228, 62, 0, name, inside, 1.62, stage, 78, size)).join("");
const people3 = [
  ["shop", shop],
  ["team chat", chat],
  ["orders", sales],
] as const;
const managing = [
  ["releases", rows("New version?", "Show Ana first.", "Live after a yes."), "tried"],
  ["access", rows("Who may do what?", "Ana: everything.", "Agent: the shop."), "coming"],
  ["scaling", rows("Getting busy?", "Add a server.", "Quiet? Remove it."), "coming"],
] as const;
const managingBrief = [
  ["releases", brief("Ana first,", "then live."), "tried"],
  ["access", brief("Ana: all.", "Agent: shop."), "coming"],
  ["scaling", brief("Busy? Add", "a server."), "coming"],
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
const base = (c: Look, phone: boolean) =>
  slab(c, 62) +
  ["run code", "keep data", phone ? "connect" : "connect machines"]
    .map((text, i) =>
      onFront(
        (i * B) / 3,
        T,
        0,
        (i ? rect(-0.5, 0, 1, 62, c.lo) : "") +
          led(c, 20, 32, true, 3.4) +
          write(text, 36, phone ? 40.5 : 38.5, phone ? 27 : 18.5, c.ink, "i6"),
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
  [["Your apps"], ["What people use, for example."]],
  [
    ["Apps that manage", "your cloud"],
    ["They decide how it behaves.", "You can change every one."],
  ],
  [["A few primitives"], ["Small, and they stay put."]],
] as const;
export const layersTitle =
  "Three layers. At the bottom a few primitives: run code, keep data, connect machines. On top the apps people use: a shop, a team chat, orders. These are only examples. In between are the apps that manage the cloud itself. One of them, releases, ran in an experiment. Access and scaling are dashed, because they are still coming.";
const says = (c: Look, i: number, x: number, y: number, g: number) => {
  const [head, more] = texts[i]!;
  return (
    head
      .map((text, k) => write(text, x, y + g * k * 1.12, g, i === 1 ? (c.name === "light" ? c.blue : c.blueTop) : c.ink, "i6", -0.02))
      .join("") +
    more.map((text, k) => write(text, x, y + g * (1.25 + (head.length - 1) * 1.12 + k * 0.92), g * 0.68, quiet(c), "i4")).join("") +
    (i === 1 ? sign(c, x, y + g * 4.55, g * 0.62, "tried", [TRIED]) + sign(c, x, y + g * 5.5, g * 0.62, "coming", ["coming"]) : "")
  );
};
const stack = (c: Look, x: number, y: readonly [number, number, number], s: number, posts1: number, posts2: number, phone = false) =>
  group(x, y[1], posts(c, posts2), s) +
  group(x, y[2], spot(350, 90, 460, 100) + base(c, phone), s) +
  group(x, y[0], posts(c, posts1), s) +
  group(x, y[1], spot(350, 80, 520, 130) + blueSlab(c) + row(c, phone ? managingBrief : managing, phone ? 17 : 13), s) +
  group(x, y[0], slab(c, 14) + row(c, people3, phone ? 17 : 13), s);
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
      stack(c, 50, [230, 640, 980], s, 420, 370, true) +
        says(c, 0, 40, 62, 38) +
        write("Apps that manage your cloud", 40, 480, 38, c.name === "light" ? c.blue : c.blueTop, "i6", -0.02) +
        sign(c, 40, 524, 25, "tried", [TRIED]) +
        sign(c, 420, 524, 25, "coming", ["coming"]) +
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
type Step = readonly [says: string, app: string, content: Content, stage: Stage];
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
          three.map(([, name, content, stage], i) => pane(c, 30 + i * 350, 112, 0, name, content, 1.82, stage, H)).join("") +
          three.map(([text], i) => tag(c, 143 + i * 350, 115, 212, text, 21)).join(""),
        0.92,
      ) +
        sign(c, 1000, 40, 19, "tried", [TRIED]) +
        sign(c, 1000, 70, 19, "coming", ["coming"]),
    ),
  narrow: (c: Look) =>
    picture(
      c,
      720,
      1560,
      0,
      title,
      three
        .map(([text, name, content, stage], i) =>
          group(
            88,
            396 + i * 482,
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
              pane(c, 76, 86, 0, name, content, 2.72, stage, H) +
              tag(c, 250, 89, 300, text, 31),
            0.9,
          ),
        )
        .join("") +
        sign(c, 48, 50, 25, "tried", [TRIED]) +
        sign(c, 430, 50, 25, "coming", ["coming"]),
    ),
});
export const changeTitle =
  "You tell your agent: from now on, show me every new version first. It adds two lines to releases.js, the app that handles every new version. It shows you the new guestbook. You say yes, and it goes live. The app in the middle ran in an experiment. The rest is dashed, because it is still coming.";
export const change = story(changeTitle, [
  ["You say it", "your agent", asked, "coming"],
  ["The app changes", "releases.js", changed, "tried"],
  ["You say yes", "your agent", shown, "coming"],
]);
