// The pictures of docs/build-your-own.md: fifteen ideas, and the three patterns behind them.
import {
  type Look,
  width,
  write,
  centered,
  at,
  poly,
  line,
  rect,
  group,
  onFront,
  box,
  miniPc,
  tower,
  outline,
  floor,
  picture,
} from "./kit";
import { ring, band, more, planned, dashed, database, door, cubes, steps, L, S, pc, page, gap, twoNetworks } from "./things";
import { quiet, tint, deep, type Stage, type Content, pane, sign, TRIED, shop, branches } from "./windows";

const green = (c: Look) => (c.name === "light" ? "#0b8f5a" : "#3ddc97");
const row = (c: Look, y: number, text: string, colour = c.ink) => write(text, 9, y, 11, colour, "i5");
const tick = (c: Look, y: number) =>
  line(
    [
      [107, y - 4],
      [110, y - 1],
      [115, y - 8],
    ],
    c.blue,
    2,
  );
/** Three things to do, one after another. `done` of them have a tick, the next one waits. */
const todo =
  (done: number, ...what: readonly string[]): Content =>
  (c) =>
    what
      .map(
        (text, i) =>
          (i === done ? rect(5, 26 + i * 20, 116, 18, tint(c), 3) : "") +
          row(c, 39 + i * 20, text, i === done ? deep(c) : c.ink) +
          (i < done ? tick(c, 39 + i * 20) : ""),
      )
      .join("");
const typing: Content = (c) => {
  const cursor = (x: number, y: number, who: string, colour: string) =>
    rect(x, y - 8, 1.8, 13, colour) +
    rect(x, y - 17, width(who, 8, "i6") + 7, 10.5, colour, 2) +
    write(who, x + 3.5, y - 9, 8, c.card, "i6");
  return (
    rect(9, 40, 62, 6, c.soft, 2) +
    [94, 106, 78, 100].map((b, i) => rect(9, 55 + i * 11, b, 4, c.faint, 2)).join("") +
    cursor(74, 43, "Ana", c.blue) +
    cursor(88, 90, "Jo", green(c))
  );
};
const terminal =
  (...text: readonly string[]): Content =>
  (c) =>
    rect(5, 25, 116, 69, c.glass[1]!, 3) + text.map((t, i) => write(t, 12, 41 + i * 17, 11.5, i ? "#8fb1ff" : "#dfe5ef", "m")).join("");
const asleep: Content = (c) =>
  rect(5, 25, 116, 69, tint(c), 3) +
  (
    [
      [40, 78, 20],
      [60, 63, 26],
      [84, 48, 32],
    ] as const
  )
    .map(([x, y, g]) => write("z", x, y, g, c.blueTop, "i6"))
    .join("");
const wish: Content = (c) =>
  rect(17, 26, 104, 28, c.blue, 6) +
  write("A holiday planner", 23, 38, 9.6, "#ffffff", "i5") +
  write("for our team.", 23, 49, 9.6, "#ffffff", "i5") +
  Array.from({ length: 10 }, (_, i) =>
    rect(7 + (i % 5) * 15, 60 + Math.floor(i / 5) * 14, 12.5, 11.5, [2, 3, 8].includes(i) ? c.blueTop : tint(c), 2),
  ).join("") +
  write("Done.", 87, 80, 10.5, deep(c), "i6");
const talk: Content = (c) =>
  rect(26, 27, 95, 17, c.blue, 6) +
  write("What do we sell?", 32, 39, 9.6, "#ffffff", "i5") +
  rect(5, 49, 88, 28, tint(c), 6) +
  rect(12, 57, 68, 4, c.blueTop, 2, 'opacity=".6"') +
  rect(12, 66, 48, 4, c.blueTop, 2, 'opacity=".6"');
const asked: Content = (c) =>
  rect(26, 28, 95, 18, c.blue, 6) +
  write("Fridays in 2027?", 34, 40.5, 9.8, "#ffffff", "i5") +
  rect(5, 54, 82, 22, tint(c), 6) +
  write("There are 53.", 13, 68.5, 10.8, deep(c), "i6");
const till: Content = (c) =>
  row(c, 39, "2 coffees") +
  write("6.40", 117 - width("6.40", 11, "i6"), 39, 11, c.ink, "i6") +
  row(c, 59, "No internet", c.name === "light" ? "#b42318" : "#ff9d92") +
  rect(5, 66, 116, 18, tint(c), 3) +
  row(c, 79, "3 sales to send", deep(c));
const guard: Content = (c) =>
  row(c, 39, "Team") + tick(c, 39) + row(c, 58, "Guests") + tick(c, 58) + write("until Friday", 9, 70, 8.6, c.soft, "i5") + "";

/** A cylinder that is planned. */
const laterDatabase = (c: Look, cx: number, cy: number, r: number, h: number) =>
  dashed(band(cx, cy, r, 0, h, "url(#plan)", c.blue) + poly(ring(cx, cy, r, h), c.card, c.blue)) +
  dashed([1, 2].map((i) => line(ring(cx, cy, r, (i * h) / 3, -12, 168), c.blue, 1)).join(""));
const say = (c: Look, x: number, y: number, z: number, text: string, size: number) => {
  const [a, b] = at(x, y, z);
  return centered(text, a, b, size, c.name === "light" ? c.blue : "#a9c2ff", "i6");
};
/** Each with a window and a database of its own. Those that sleep are pale. */
const own = (c: Look, names: readonly string[], awake: (i: number) => boolean = () => true) =>
  names
    .map((name, i) => {
      const drawn = pane(c, 5 + i * 82, 34, 0, name, shop, 0.6, "today", 78, 18) + database(c, 44 + i * 82, 100, 20, 30);
      return awake(i) ? drawn : `<g opacity=".34">${drawn}</g>` + say(c, 44 + i * 82, 40, 58, "z z", 24);
    })
    .join("");
const laterBox = (c: Look, x: number, y: number, z: number, b: number, t: number, h: number) =>
  dashed(box(c, x, y, z, b, t, h, planned(c)));
const laterCloud = (c: Look, x: number, y: number, z: number, s: number) => {
  const face = outline([
    [24 * s, 26 * s, 20 * s],
    [48 * s, 38 * s, 25 * s],
    [72 * s, 25 * s, 19 * s],
  ]).map(([a, b]) => at(x + a, y, z + b));
  return poly(face, "url(#plan)") + poly(face, "none", c.blue, 1.8, 'stroke-dasharray="6 4.5"');
};
const customer = (c: Look, x: number, y: number, z: number, name: string) =>
  laterCloud(c, x, y, z, 1.12) + onFront(x, y, z + 32, centered(name, 53, 8, 13, deep(c), "i6"));

type Idea = { title: string; text: string; stage: Stage; draw: (c: Look) => string };
const ideas: readonly Idea[] = [
  {
    title: "Google Docs",
    text: "Everyone types at once",
    stage: "today",
    draw: (c) => pane(c, 36, 62, 0, "party plan", typing, 1.36, "today", 100),
  },
  { title: "Shopify", text: "Every shop has its own data", stage: "today", draw: (c) => own(c, ["tea", "books", "bikes"]) },
  {
    title: "Pi or OpenCode",
    text: "An agent of your own",
    stage: "today",
    draw: (c) => pane(c, 36, 62, 0, "Ana's agent", asked, 1.36, "today", 90),
  },
  {
    title: "Zapier",
    text: "It asks before it pays",
    stage: "today",
    draw: (c) => pane(c, 36, 62, 0, "invoices", todo(1, "Read the invoice", "Ask the boss", "Pay"), 1.36, "today", 90),
  },
  {
    title: "GitHub",
    text: "Every branch has a preview",
    stage: "tried",
    draw: (c) => pane(c, 36, 62, 0, "our code", branches, 1.36, "tried", 100),
  },
  { title: "Kubernetes service", text: "A cluster when you need one", stage: "tried", draw: (c) => cubes(c, 68, 36) },
  { title: "Tailscale", text: "Your machines, one private net", stage: "tried", draw: twoNetworks },
  {
    title: "boat.dev",
    text: "A computer for every agent",
    stage: "coming",
    draw: (c) =>
      pane(c, 2, 62, 0, "agent 1", terminal("$ bun test", "12 passed", "$"), 0.94, "coming", 100, 15) +
      pane(c, 130, 62, 0, "agent 2", asleep, 0.94, "coming", 100, 15),
  },
  {
    title: "Lovable",
    text: "One sentence, one app",
    stage: "coming",
    draw: (c) => pane(c, 36, 62, 0, "new app", wish, 1.36, "coming", 92),
  },
  {
    title: "AI at home",
    text: "The computer under the desk",
    stage: "coming",
    draw: (c) => tower(c, 14, 8, 0, 122) + pane(c, 92, 84, 0, "our AI", talk, 1.14, "coming", 84),
  },
  {
    title: "Neon",
    text: "Postgres that falls asleep",
    stage: "coming",
    draw: (c) =>
      dashed(line([at(112, 74, 30), at(178, 74, 30)], c.blue, 2.4)) +
      laterDatabase(c, 76, 66, 46, 96) +
      laterDatabase(c, 196, 80, 27, 50) +
      say(c, 76, 66, 128, "shop", 17) +
      say(c, 196, 80, 72, "test", 17),
  },
  {
    title: "Okta",
    text: "A door in front of every app",
    stage: "coming",
    draw: (c) => door(c, 22, 52) + pane(c, 116, 76, 0, "may enter", guard, 0.98, "coming", 80, 15),
  },
  {
    title: "Autoscaling",
    text: "Ten more servers for one night",
    stage: "coming",
    draw: (c) =>
      miniPc(c, 8, 28) +
      [0, 1].map((i) => laterBox(c, 118 + i * 66, 30, 0, 54, 74, 100)).join("") +
      [0, 1]
        .map((i) =>
          onFront(118 + i * 66, 104, 100, [0, 1, 2, 3].map((k) => rect(8, 12 + k * 20, 38, 11, "none", 2, `stroke="${c.blue}"`)).join("")),
        )
        .join("") +
      say(c, 178, 60, 128, "rented", 17),
  },
  {
    title: "A till",
    text: "It sells without internet",
    stage: "coming",
    draw: (c) => pane(c, 36, 62, 0, "shop 214", till, 1.36, "coming", 90),
  },
  {
    title: "Cloudflare",
    text: "A small cloud per customer",
    stage: "coming",
    draw: (c) => customer(c, 76, 34, 62, "Lee") + customer(c, 6, 88, 8, "Ada") + customer(c, 134, 88, 8, "Kim"),
  },
];
const groups = [
  { stage: "today", head: ["The parts", "run today"], more: ["Not built yet."] },
  { stage: "tried", head: ["The core", "already ran"], more: [TRIED, "Not in akua yet."] },
  { stage: "coming", head: ["A part is", "still coming"], more: ["coming"] },
] as const;
const ideasTitle = `Build your own. Fifteen ideas in three groups. The parts run today, but we have not built these yet: ${ideas
  .filter((d) => d.stage === "today")
  .map((d) => d.title)
  .join(", ")}. The core already ran in an experiment: ${ideas
  .filter((d) => d.stage === "tried")
  .map((d) => d.title)
  .join(", ")}. Dashed, because a part is still coming: ${ideas
  .filter((d) => d.stage === "coming")
  .map((d) => d.title)
  .join(", ")}.`;
const tile = (c: Look, d: Idea, middle: number, y: number, scale: number, big: number, small: number) =>
  group(middle - 134 * scale, y + 148 * scale, floor(c, 0, 0, 250, 130, 14) + d.draw(c), scale) +
  centered(d.title, middle, y + 250 * scale + big, big, c.ink, "i6", -0.02) +
  centered(d.text, middle, y + 250 * scale + big + small * 1.6, small, quiet(c));
const heading = (c: Look, i: number, x: number, y: number, size: number, small: number, flat = false) => {
  const g = groups[i]!,
    blue = c.name === "light" ? c.blue : c.blueTop,
    under = y + size * (flat ? 0 : 1.12) + small * 1.9;
  return (
    (flat
      ? write(g.head.join(" "), x, y, size, blue, "i6", -0.02)
      : g.head.map((t, k) => write(t, x, y + k * size * 1.12, size, blue, "i6", -0.02)).join("")) +
    (g.stage === "today"
      ? write(g.more.join(" "), x + width(g.head.join(" "), size, "i6", -0.02) + small * 1.4, y - small * 0.12, small, quiet(c))
      : flat
        ? sign(c, x + width(g.head.join(" "), size, "i6", -0.02) + small * 1.4, y - small * 0.12, small, g.stage, [g.more[0]])
        : sign(c, x, under, small, g.stage, [g.more[0]]) +
          g.more
            .slice(1)
            .map((t) => write(t, x, under + small * 1.6, small, quiet(c)))
            .join(""))
  );
};
const inGroup = (stage: Stage) => ideas.filter((d) => d.stage === stage);
export const buildYourOwn = {
  wide: (c: Look) => {
    const cell = 305,
      high = 316,
      x = (i: number) => 30 + cell * i + cell / 2,
      put = (list: readonly Idea[], from: number, y: number) => list.map((d, i) => tile(c, d, x(from + i), y, 0.92, 25, 17.5)).join("");
    return picture(
      c,
      1280,
      1452,
      0,
      ideasTitle,
      more(c) +
        heading(c, 0, 54, 74, 33, 18, true) +
        put(inGroup("today"), 0, 110) +
        heading(c, 1, 54, 220 + high, 33, 18) +
        put(inGroup("tried"), 1, 116 + high) +
        heading(c, 2, 54, 154 + high * 2, 33, 18, true) +
        put(inGroup("coming").slice(0, 4), 0, 190 + high * 2) +
        put(inGroup("coming").slice(4), 0, 190 + high * 3),
    );
  },
  narrow: (c: Look) => {
    const cell = 344,
      high = 384,
      x = (i: number) => 16 + cell * i + cell / 2,
      put = (list: readonly Idea[], first: number, y: number) =>
        list.map((d, i) => tile(c, d, x((first + i) % 2), y + Math.floor((first + i) / 2) * high, 1.04, 31, 23)).join("");
    return picture(
      c,
      720,
      116 + high * 8 + 70,
      0,
      ideasTitle,
      more(c) +
        heading(c, 0, 40, 86, 44, 23.5, true) +
        put(inGroup("today"), 0, 106) +
        heading(c, 1, 40, 246 + high * 2, 44, 23.5) +
        put(inGroup("tried"), 1, 106 + high * 2) +
        heading(c, 2, 40, 152 + high * 4, 44, 25, true) +
        put(inGroup("coming"), 0, 172 + high * 4),
    );
  },
};

// The three patterns ----------------------------------------------------------------------------------------------------

export const oneEach = steps(
  "One thing, one object. Three shops, each with a program and a database of its own. Two of them sleep, because nobody needs them now. When a machine dies, its objects go on at another one.",
  [
    {
      title: "Each has its own",
      text: ["A small program and", "a database, for one shop"],
      draw: (c) => own(c, ["tea", "books", "bikes"]),
    },
    {
      title: "Most of them sleep",
      text: ["No work, no program.", "A request wakes it up"],
      draw: (c) => own(c, ["tea", "books", "bikes"], (i) => i === 1),
    },
    {
      title: "They move",
      text: ["If a machine dies, its", "objects go on at another"],
      draw: (c) => pc(c, L, false) + gap(c, L) + pc(c, S) + page(c, S, "books"),
    },
  ],
);
/** `top` is where the line to it ends. */
type Hand = { title: string; text: readonly string[]; stage: Stage; top: number; draw: (c: Look) => string };
const head: Hand = {
  title: "One head",
  text: ["The agent's loop,", "in an object"],
  stage: "today",
  top: 60,
  draw: (c) => pane(c, 36, 62, 0, "Ana's agent", todo(1, "Ask the model", "Use a hand", "Remember"), 1.36, "today", 90),
};
/** From cheap to expensive, and they grow on the way. */
const hands: readonly Hand[] = [
  {
    title: "Another app",
    text: ["One call inside", "your cloud"],
    stage: "today",
    top: 142,
    draw: (c) =>
      pane(
        c,
        76,
        62,
        0,
        "calendar",
        (l) => tick(l, 40) + rect(9, 36, 78, 5, l.soft, 2) + rect(9, 50, 60, 5, l.faint, 2),
        0.76,
        "today",
        64,
        16,
      ),
  },
  {
    title: "A piece of code",
    text: ["In a box of its own,", "without network"],
    stage: "today",
    top: 74,
    draw: (c) => pane(c, 52, 62, 0, "count.js", terminal("fridays(2027)", "53"), 1.12, "today", 100, 14),
  },
  {
    title: "A Linux computer",
    text: ["In a container, only", "while it is needed"],
    stage: "coming",
    top: 30,
    draw: (c) =>
      laterBox(c, 26, 24, 0, 190, 84, 132) +
      onFront(
        26,
        108,
        132,
        rect(16, 18, 158, 96, c.glass[1]!, 5) +
          ["$ cargo test", "42 passed", "$"].map((t, i) => write(t, 28, 46 + i * 25, 17, i ? "#8fb1ff" : "#dfe5ef", "m")).join(""),
      ),
  },
];
const handsTitle =
  "Head and hands. One head: the loop of an agent, in an object. Three hands, from cheap to expensive: another app, a piece of code without network, and a Linux computer in a container, only while it is needed. The last one is dashed, because it is still coming.";
const scene = (c: Look, d: Hand, middle: number, y: number, scale: number, big: number, small: number) =>
  group(middle - 134 * scale, y + 148 * scale, floor(c, 0, 0, 250, 130, 14) + d.draw(c), scale) +
  centered(d.title, middle, y + 250 * scale + big, big, c.ink, "i6", -0.02) +
  d.text.map((words, k) => centered(words, middle, y + 250 * scale + big + (k + 1) * small * 1.42 + 5, small, quiet(c))).join("");
/** The lines from the head to its hands. The one to a hand that is coming is dashed. */
const wires = (c: Look, from: readonly [number, number], y: number, to: readonly number[], down: (d: Hand) => number) =>
  hands
    .map((d, i) => {
      const path = line([from, [from[0], y], [to[i]!, y], [to[i]!, down(d)]], c.blue, 2.6);
      return d.stage === "today" ? path : dashed(path);
    })
    .join("");
const prices = (c: Look, from: number, to: number, y: number, size: number) => {
  const a = from + width("cheap", size, "i6") + 16,
    b = to - width("expensive", size, "i6") - 16;
  return (
    write("cheap", from, y, size, deep(c), "i6") +
    write("expensive", to - width("expensive", size, "i6"), y, size, deep(c), "i6") +
    line(
      [
        [a, y - size * 0.32],
        [b, y - size * 0.32],
      ],
      c.faint,
      2,
    ) +
    line(
      [
        [b - 8, y - size * 0.32 - 6],
        [b, y - size * 0.32],
        [b - 8, y - size * 0.32 + 6],
      ],
      c.faint,
      2,
    )
  );
};
const comingSign = (c: Look, middle: number, y: number, size: number) =>
  sign(c, middle - (size * 2.2 + width("coming", size, "i5")) / 2, y, size, "coming", ["coming"]);
export const headAndHands = {
  wide: (c: Look) => {
    const x = (i: number) => 172 + i * 312,
      to = [1, 2, 3].map(x);
    return picture(
      c,
      1280,
      462,
      0,
      handsTitle,
      more(c) +
        wires(c, [x(0), 58 + head.top * 0.94], 30, to, (d) => 58 + d.top * 0.94) +
        scene(c, head, x(0), 58, 0.94, 25, 18) +
        hands.map((d, i) => scene(c, d, to[i]!, 58, 0.94, 25, 18)).join("") +
        comingSign(c, to[2]!, 408, 18) +
        prices(c, to[0]! - 60, to[2]! + 110, 446, 18),
    );
  },
  narrow: (c: Look) => {
    const to = [122, 360, 598];
    return picture(
      c,
      720,
      886,
      0,
      handsTitle,
      more(c) +
        scene(c, head, 360, 0, 1.28, 36, 25) +
        wires(c, [360, 452], 482, to, (d) => 510 + d.top * 0.82) +
        hands.map((d, i) => scene(c, d, to[i]!, 510, 0.82, 26, 21)).join("") +
        comingSign(c, to[2]!, 836, 21) +
        prices(c, 24, 696, 872, 23),
    );
  },
};
export const stepByStep = steps(
  "Trigger, steps, a yes. A message comes in and wakes a workflow. It remembers every finished step, so it goes on at the right place after a crash. Then it waits until a person says yes, even if the program is killed in the meantime.",
  [
    {
      title: "Something happens",
      text: ["A push, a message,", "or the clock strikes six"],
      draw: (c) =>
        pane(
          c,
          36,
          62,
          0,
          "inbox",
          (l) =>
            rect(5, 27, 116, 25, l.blue, 5) +
            write("New invoice", 12, 43.5, 12, "#ffffff", "i6") +
            rect(5, 58, 90, 5, l.faint, 2) +
            rect(5, 68, 64, 5, l.faint, 2),
          1.36,
          "today",
          82,
        ),
    },
    {
      title: "Step by step",
      text: ["Finished steps stay done,", "also after a crash"],
      draw: (c) => pane(c, 36, 62, 0, "invoices", todo(1, "Read the invoice", "Ask the boss", "Pay"), 1.36, "today", 90),
    },
    {
      title: "It waits for a yes",
      text: ["Even if the program is", "killed in the meantime"],
      draw: (c) =>
        pane(
          c,
          36,
          62,
          0,
          "the boss",
          (l) =>
            rect(5, 27, 92, 30, tint(l), 6) +
            write("Pay 240 euros to", 11, 39.5, 9.8, l.ink, "i5") +
            write("the bakery?", 11, 51, 9.8, l.ink, "i5") +
            rect(82, 62, 38, 17, l.blue, 7) +
            centered("Yes.", 101, 74, 10.5, "#ffffff", "i6"),
          1.36,
          "today",
          86,
        ),
    },
  ],
);
