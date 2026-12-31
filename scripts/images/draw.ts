// Draws every picture in docs/images: `bun install && bun draw.ts`.
// Each one comes for light and dark pages, wide and narrow. What exists is drawn solid, what is planned is dashed.
// The pictures for sharing are PNGs, because that is what other sites ask for.
import { Resvg } from "@resvg/resvg-js";
import { mkdirSync, rmSync } from "node:fs";
import {
  app,
  at,
  badge,
  box,
  centered,
  cloud,
  dark,
  desk,
  dot,
  floor,
  fonts,
  group,
  guests,
  headline,
  light,
  line,
  led,
  miniPc,
  mug,
  n,
  onFront,
  onTop,
  outline,
  picture,
  plant,
  poly,
  rack,
  rect,
  server,
  shadow,
  shark,
  tower,
  width,
  write,
  type Circle,
  type Font,
  type Look,
  type Point,
} from "./kit";

const glow = (x: number, y: number, rx: number, ry: number) => {
  const [a, b] = at(x, y);
  return `<ellipse cx="${n(a)}" cy="${n(b)}" rx="${rx}" ry="${ry}" fill="url(#spot)"/>`;
};
const ring = (cx: number, cy: number, r: number, z: number, from = 0, to = 360) =>
  Array.from({ length: 61 }, (_, i) => {
    const q = ((from + ((to - from) * i) / 60) * Math.PI) / 180;
    return at(cx + r * Math.cos(q), cy + r * Math.sin(q), z);
  });
/** The visible part of an upright cylinder between two heights. */
const band = (cx: number, cy: number, r: number, from: number, to: number, fill: string, stroke = "none") =>
  poly([...ring(cx, cy, r, to, -12, 168), ...ring(cx, cy, r, from, 168, -12)], fill, stroke);
const wire = (c: Look, points: readonly (readonly [number, number])[], more = "") =>
  line(
    points.map(([x, y]) => at(x, y)),
    more ? c.lo : c.blue,
    3.2,
    more,
  );
const quiet = (c: Look) => (c.name === "light" ? "#5f6977" : c.soft);
const book = (c: Look, last = "nice cloud") => guests(c, ["Ada was here", "hi from Jo", last]);

// The picture at the very top: you switch it on, and the machines are a cloud --------------------------------------------

/** A big switch lying on the floor. It is drawn on. The classes let it start off. */
const bigSwitch = (c: Look, x: number, y: number, b: number, t: number) => {
  const foot = 20,
    knob = 26,
    r = t / 2;
  const pill = (z: number, more = 0) => {
    const points: Point[] = [],
      arc = (cx: number, from: number) => {
        for (let i = 0; i <= 24; i++) {
          const q = ((from + i * 7.5) * Math.PI) / 180;
          points.push(at(cx + (r + more) * Math.cos(q), y + r + (r + more) * Math.sin(q), z));
        }
      };
    arc(x + b - r, -90);
    arc(x + r, 90);
    return points;
  };
  const pile = (from: number, to: number, points: (z: number) => Point[], fill: string) => {
    let out = "";
    for (let z = from; z < to; z += 2) out += poly(points(z), fill);
    return out;
  };
  const disc = (z: number) => ring(x + b - r, y + r, r - 11, z);
  const word = (text: string, px: number, k: string) =>
    `<g class="${k}">${onTop(x, y, foot, write(text, px, t / 2 + t * 0.2, t * 0.56, "#ffffff", "i6", -0.03))}</g>`;
  const off = c.name === "light" ? "#98a2b1" : "#4a505c";
  return (
    poly(pill(0, 14), c.glow, "none", 0, `class="lit" opacity="${c.glowA}" filter="url(#near)"`) +
    pile(0, foot, pill, c.blueSide) +
    poly(pill(foot), c.blue, c.blueTop, 2) +
    word("on", r * 0.62, "lit") +
    `<g class="unlit">${pile(0, foot, pill, c.name === "light" ? "#7c8695" : "#33373f")}${poly(pill(foot), off, off, 2.6)}${onTop(x, y, foot, write("off", b - r * 0.55 - width("off", t * 0.56, "i6", -0.03), t / 2 + t * 0.2, t * 0.56, "#ffffff", "i6", -0.03))}</g>` +
    `<g class="knob">${poly(
      disc(foot).map(([a, d]) => [a - 3, d + 7] as const),
      "#0b1b4a",
      "none",
      0,
      'opacity=".35" filter="url(#near)"',
    )}${pile(foot, foot + knob, disc, c.name === "light" ? "#bccbf1" : "#a5b5e2")}${poly(disc(foot + knob), "#ffffff", "#dbe4fb")}</g>`
  );
};
/** Runs once when the picture appears and ends on the picture as it is drawn. Whoever asked for less motion sees only that. */
const switchOn = (dx: number, dy: number) =>
  `.unlit{opacity:0}@media (prefers-reduced-motion:no-preference){.knob{animation:knob .4s .8s cubic-bezier(.3,0,.2,1) backwards}.unlit{animation:unlit .2s 1s linear backwards}.lit{animation:lit .2s 1s linear backwards}.cloud{animation:cloud .8s 1.1s linear backwards}.apps{animation:apps .4s 1.7s cubic-bezier(.2,0,0,1) backwards}}@keyframes knob{from{transform:translate(${n(dx)}px,${n(dy)}px)}}@keyframes unlit{from{opacity:1}}@keyframes lit{from{opacity:0}}@keyframes cloud{0%{opacity:.1}15%{opacity:.7}28%{opacity:.25}50%{opacity:.95}62%{opacity:.7}100%{opacity:1}}@keyframes apps{from{opacity:0;transform:translateY(10px)}}`;
const switchMove = (b: number, t: number) => {
  const [dx, dy] = at(t - b, 0);
  return switchOn(dx, dy);
};
const part = (k: string, content: string) => `<g class="${k}">${content}</g>`;

const tiles = (c: Look, x: number, y: number, b: number, t: number, s = 48) => {
  let out = "";
  for (let i = 0; i <= b / s; i++) out += line([at(x + i * s, y), at(x + i * s, y + t)], c.faint, 1, 'opacity=".8"');
  for (let i = 0; i <= t / s; i++) out += line([at(x, y + i * s), at(x + b, y + i * s)], c.faint, 1, 'opacity=".8"');
  return out;
};
const rug = (c: Look, x: number, y: number, b: number, t: number) =>
  onTop(
    x,
    y,
    0,
    rect(0, 0, b, t, c.wash, 10, `stroke="${c.blueTop}" stroke-opacity=".45"`) +
      rect(7, 7, b - 14, t - 14, "none", 6, `stroke="${c.blueTop}" stroke-opacity=".35" stroke-dasharray="2 5" stroke-width="1.4"`),
  );
/** What is written on the front of the floor. */
const place = (c: Look, x: number, y: number, text: string, size = 14.5) =>
  onFront(x, y, 0, write(text, 0, 13 + size * 0.42, size, quiet(c), "m"));
/** A desk with a small computer on it and a bigger one below. */
const corner = (c: Look, x: number, y: number, b = 226) => {
  const leg = (a: number, d: number) => box(c, x + a, y + d, 0, 6, 6, 97, { highlight: "" });
  return (
    shadow(c, x, y, b, 104, 0, 20) +
    leg(5, 5) +
    leg(b - 11, 5) +
    tower(c, x + b - 92, y + 2, 0, 82) +
    leg(5, 93) +
    leg(b - 11, 93) +
    box(c, x, y, 97, b, 104, 7, { top: "url(#wood)" }) +
    plant(c, x + 34, y + 46, 104, 0.84) +
    miniPc(c, x + 70, y + 10, 104) +
    mug(c, x + b - 32, y + 66, 104)
  );
};
const orders = (c: Look, x: number, y: number, z: number, s: number) =>
  app(
    c,
    x,
    y,
    z,
    "orders",
    [12, 22, 30, 26, 38, 44].map((h, i) => rect(10 + i * 14, 78 - h, 9, h, i % 2 ? c.blue : c.blueTop, 1.5)).join(""),
    108,
    86,
    s,
  );

const SWITCH = [312, 128] as const;
const stage = (c: Look) => {
  const shape = outline([
    [112, 104, 104],
    [270, 196, 118],
    [478, 222, 160],
    [694, 214, 122],
    [828, 118, 118],
  ]);
  const [sx, sy] = at(0, 0, -26);
  return (
    floor(c, 0, 0, 960, 236) +
    group(sx, sy, floor(c, 284, 236, 392, 170, 22)) +
    part("lit", glow(480, 50, 560, 110)) +
    rug(c, 22, 74, 280, 146) +
    tiles(c, 622, 32, 328, 192) +
    part("cloud", cloud(c, 6, 8, 0, shape, 24)) +
    part("apps", orders(c, 454, 34, 220, 1.25) + app(c, 332, 40, 168, "guestbook", book(c), 126, 92, 1.25)) +
    part(
      "lit",
      wire(c, [
        [96, 206],
        [96, 224],
        [900, 224],
        [900, 190],
      ]) +
        wire(c, [
          [384, 224],
          [384, 150],
        ]) +
        wire(c, [
          [684, 224],
          [684, 186],
        ]) +
        wire(c, [
          [792, 224],
          [792, 186],
        ]) +
        line([at(480, 224), at(480, 236), at(480, 236, -26), at(480, 262, -26)], c.blue, 5),
    ) +
    corner(c, 44, 82) +
    server(c, 330, 46) +
    rack(c, 630, 82, 0, 226, 96, 0) +
    rack(c, 740, 82, 0, 226, 96, 1) +
    rack(c, 850, 82, 0, 169, 96, 2) +
    place(c, 26, 236, "at the desk") +
    place(c, 740, 236, "in the rack") +
    group(sx, sy, bigSwitch(c, 324, 258, ...SWITCH))
  );
};
const heroTitle =
  "You already own a cloud. Switch it on. A big switch is on, and a cloud lights up behind quite different machines: small computers at a desk, a server, and a row of racks, all with the same label. Two apps live in the cloud, not on any one of the machines.";
const hero = {
  wide: (c: Look) =>
    picture(
      c,
      1280,
      846,
      186,
      heroTitle,
      headline(c, 1280, ["You already own a cloud.", "Switch it on."], 1, 78) + group(143, 540, stage(c), 0.88),
      switchMove(...SWITCH),
    ),
  narrow: (c: Look) => {
    const shape = outline([
        [96, 110, 96],
        [262, 226, 150],
        [430, 200, 104],
        [500, 104, 96],
      ]),
      [sx, sy] = at(0, 0, -30);
    const scene =
      floor(c, 0, 0, 606, 226, 30) +
      group(sx, sy, floor(c, 100, 226, 400, 176, 22)) +
      part("lit", glow(300, 50, 380, 110)) +
      rug(c, 16, 60, 270, 130) +
      tiles(c, 420, 32, 176, 144) +
      part("cloud", cloud(c, 4, 8, 0, shape, 24)) +
      part("apps", app(c, 184, 40, 186, "guestbook", book(c), 126, 92, 1.42)) +
      part(
        "lit",
        wire(c, [
          [96, 190],
          [96, 212],
          [540, 212],
          [540, 186],
        ]) + line([at(300, 212), at(300, 226), at(300, 226, -30), at(300, 256, -30)], c.blue, 5),
      ) +
      corner(c, 34, 74) +
      rack(c, 452, 82, 0, 226, 96, 0) +
      group(sx, sy, bigSwitch(c, 136, 248, 328, 134));
    return picture(
      c,
      720,
      1090,
      330,
      heroTitle,
      headline(c, 720, ["You already", "own a cloud.", "Switch it on."], 2, 104, 104) + group(66, 786, scene, 0.84),
      switchMove(328, 134),
    );
  },
};

// And if one dies? --------------------------------------------------------------------------------------------------------

const cable = (c: Look, d: string) =>
  `<path d="${d}" fill="none" stroke="${c.mid}" stroke-width="6.4" stroke-linecap="round"/><path d="${d}" fill="none" stroke="${c.name === "light" ? "#ffffff" : "#c3cad8"}" stroke-width="3.8" stroke-linecap="round"/>`;
const plug = (c: Look, x: number, y: number) =>
  `<g transform="translate(${x} ${y}) rotate(-6)"><path d="M0 -10h18c8 0 12 5 12 10s-4 10 -12 10h-18z" fill="${c.name === "light" ? "#ffffff" : "#c3cad8"}" stroke="${c.hi}" stroke-width="1.8"/><path d="M30 -4.6h12M30 4.6h12" stroke="${c.hi}" stroke-width="3" stroke-linecap="round"/></g>`;
const thief = (c: Look, x: number, y: number, s: number) =>
  group(
    x,
    y,
    cable(c, "M312 150C276 168 258 72 214 67C190 64 162 58 150 72C132 122 168 200 74 268") + plug(c, 312, 150) + shark(0, -25, 226, "s"),
    s,
  );
const numbers = (c: Look, xs: readonly number[], y: number, size: number, small: number, gone = "missing afterwards") =>
  (
    [
      ["4,563", "orders confirmed"],
      ["0", gone],
      ["6.2 s", "longest pause"],
    ] as const
  )
    .map(
      ([big, what], i) =>
        write(big, xs[i]!, y, size, i === 1 ? c.blue : c.ink, "i6", -0.035) + write(what, xs[i]! + 2, y + small * 1.75, small, quiet(c)),
    )
    .join("");
const plugTitle =
  "The Akua shark swims off with the power cord of a small computer, which is dark now. The guestbook that ran there carries on at the machine next to it. 4,563 orders confirmed, 0 missing afterwards, longest pause 6.2 seconds.";
const left = (c: Look, floorWidth: number, scale: number) =>
  floor(c, 0, 0, floorWidth, 236) +
  glow(floorWidth * 0.62, 100, 300, 115) +
  wire(c, [
    [232, 224],
    [floorWidth - 78, 224],
    [floorWidth - 78, 196],
  ]) +
  wire(c, [
    [320, 224],
    [320, 170],
  ]) +
  wire(
    c,
    [
      [76, 224],
      [214, 224],
    ],
    'stroke-dasharray="2 9"',
  ) +
  miniPc(c, 40, 100, 0, false) +
  server(c, 226, 74) +
  app(c, 222, 122, 40, "guestbook", book(c, "still here"), 126, 92, scale);
const failure = {
  wide: (c: Look) =>
    picture(
      c,
      1280,
      590,
      0,
      plugTitle,
      group(420, 184, left(c, 700, 1.15) + rack(c, 452, 76, 0, 188, 96, 0) + rack(c, 562, 76, 0, 188, 96, 1), 0.97) +
        thief(c, 58, 96, 0.98) +
        numbers(c, [92, 520, 880], 512, 58, 21),
    ),
  narrow: (c: Look) =>
    picture(
      c,
      720,
      790,
      0,
      plugTitle,
      group(62, 402, left(c, 560, 1.42) + rack(c, 440, 76, 0, 188, 96, 0), 0.92) +
        thief(c, 22, 90, 0.96) +
        numbers(c, [46, 330, 500], 700, 66, 26, "missing"),
    ),
};

// What stands on it -------------------------------------------------------------------------------------------------------

const more = (c: Look) =>
  `<defs><linearGradient id="tin"><stop stop-color="${c.front[1]}"/><stop offset=".25" stop-color="${c.name === "light" ? "#ffffff" : "#7d8596"}"/><stop offset="1" stop-color="${c.side[1]}"/></linearGradient><linearGradient id="label"><stop stop-color="${c.blueSide}"/><stop offset=".3" stop-color="${c.blueTop}"/><stop offset=".55" stop-color="${c.blue}"/><stop offset="1" stop-color="${c.blueSide}"/></linearGradient><radialGradient id="well"><stop stop-color="#ffffff" stop-opacity=".9"/><stop offset="1" stop-color="${c.blueTop}" stop-opacity=".25"/></radialGradient><linearGradient id="plan" x2="0" y2="1"><stop stop-color="${c.name === "light" ? "#ffffff" : "#24315c"}"/><stop offset="1" stop-color="${c.name === "light" ? "#e3ebff" : "#1a2446"}"/></linearGradient></defs>`;
const planned = (c: Look) => ({ front: "url(#plan)", side: "url(#plan)", top: "url(#plan)", edge: c.blue, highlight: "" });
const dashed = (content: string) => `<g stroke-dasharray="5 4.5">${content}</g>`;
const database = (c: Look, cx: number, cy: number, r: number, h: number, z = 0) => {
  let out = z ? "" : poly(ring(cx + 4, cy + 26, r, 0), c.shadow, "none", 0, `opacity="${c.shadowA}" filter="url(#near)"`);
  for (let i = 0; i < 3; i++) {
    const to = z + ((i + 1) * h) / 3;
    out +=
      band(cx, cy, r, z + (i * h) / 3 + 3, to, "url(#label)", c.blueSide) +
      poly(ring(cx, cy, r, to), i === 2 ? c.blueTop : c.blueSide, c.blueSide);
  }
  return out;
};
const network = (c: Look, x: number, y: number) => {
  const p = [at(x + 14, y + 30, 26), at(x + 60, y + 30, 96), at(x + 104, y + 30, 34), at(x + 60, y + 30, 40)] as const;
  return (
    dashed(line([p[0], p[1], p[2], p[0]], c.blue, 1.8) + [p[0], p[1], p[2]].map((q) => line([q, p[3]], c.blue, 1.8)).join("")) +
    p
      .map(
        ([a, b], i) =>
          `<circle cx="${n(a)}" cy="${n(b)}" r="${i === 3 ? 11 : 14}" fill="${c.card}" stroke="${c.blue}" stroke-width="1.8" stroke-dasharray="5 4"/>`,
      )
      .join("")
  );
};
const doorway = "M14 132V44a25 25 0 0 1 50 0V132";
const door = (c: Look, x: number, y: number) =>
  dashed(
    box(c, x, y, 0, 78, 22, 132, planned(c)) +
      onFront(x, y + 22, 132, `<path d="${doorway}" fill="${c.card}" fill-opacity=".7" stroke="${c.blue}" stroke-width="1.6"/>`),
  ) + onFront(x, y + 22, 132, dot(55, 88, 3.4, c.blue));
const containers = (c: Look, x: number, y: number) => {
  const one = (a: number, z: number) =>
    box(c, x + a, y, z, 62, 58, 40, planned(c)) +
    onFront(x + a, y + 58, z + 40, [0, 1, 2, 3, 4].map((i) => rect(8 + i * 11, 7, 1.4, 26, c.blue, 0, 'opacity=".6"')).join(""));
  return dashed(one(0, 0) + one(66, 0) + one(32, 41));
};
const cluster = (c: Look, x: number, y: number) =>
  dashed(
    [0, 1, 2]
      .flatMap((z) =>
        [0, 1].flatMap((d) =>
          [0, 1, 2].filter((a) => z < 2 || (a < 2 && d > 0)).map((a) => box(c, x + a * 37, y + d * 37, z * 36, 32, 32, 32, planned(c))),
        ),
      )
      .join(""),
  );
/** Machines side by side: together they are the ground on which everything stands. */
const ground = (c: Look, b: number, t: number, count: number) => {
  const one = b / count;
  return (
    floor(c, 0, 0, b, t, 46) +
    Array.from({ length: count }, (_, i) =>
      onFront(
        i * one,
        t,
        0,
        (i ? rect(-0.5, 0, 1, 46, c.lo) : "") +
          badge(c, 12, 16) +
          [0, 1, 2, 3].map((q) => rect(62 + q * 21, 10, 17, 26, "url(#glass)", 2)).join("") +
          led(c, one - 14, 23),
      ),
    ).join("")
  );
};
const label = (c: Look, x: number, y: number, z: number, text: string, solid: boolean, size = 17.5) => {
  const b = width(text, size, "i5") + size * 1.5,
    [a, d] = at(x, y, z);
  return (
    line([[a, d], at(x, y, z - 26)], c.blue, 1.5, solid ? "" : 'stroke-dasharray="4 4"') +
    rect(
      a - b / 2,
      d - size * 1.9,
      b,
      size * 1.9,
      solid ? c.blue : c.card,
      size,
      solid ? "" : `stroke="${c.blue}" stroke-width="1.5" stroke-dasharray="5 4"`,
    ) +
    write(text, a - b / 2 + size * 0.75, d - size * 0.6, size, solid ? "#ffffff" : c.name === "light" ? c.blue : "#a9c2ff", "i5")
  );
};
const legend = (c: Look, x: number, y: number, size: number) => {
  const h = size * 1.1,
    next = x + h * 2.2 + width("works today", size, "i5") + size * 1.6;
  return (
    rect(x, y - h * 0.82, h * 1.5, h, c.blue, 5) +
    write("works today", x + h * 1.95, y, size, quiet(c), "i5") +
    rect(next, y - h * 0.82, h * 1.5, h, c.card, 5, `stroke="${c.blue}" stroke-width="1.5" stroke-dasharray="5 4"`) +
    write("still ahead", next + h * 1.95, y, size, quiet(c), "i5")
  );
};
const topTitle =
  "A row of machines is the ground. On it stand your app and a database, drawn solid, because they work today. A private network, a front door, containers and Kubernetes have dashed lines, because they are still ahead.";
const onTopOf = {
  wide: (c: Look) => {
    const names = [
      ["Your app", 100, 94, 142],
      ["Database", 268, 92, 142],
      ["Private network", 426, 92, 146],
      ["Front door", 573, 87, 170],
      ["Containers", 726, 91, 120],
      ["Kubernetes", 900, 91, 146],
    ] as const;
    return picture(
      c,
      1280,
      520,
      0,
      topTitle,
      more(c) +
        legend(c, 798, 52, 18) +
        group(
          110,
          262,
          ground(c, 985, 176, 5) +
            glow(200, 80, 300, 90) +
            app(c, 30, 88, 0, "guestbook", book(c), 126, 96, 1.1) +
            database(c, 268, 92, 50, 104) +
            network(c, 366, 62) +
            door(c, 534, 76) +
            containers(c, 662, 62) +
            cluster(c, 846, 56) +
            names.map(([text, x, y, z], i) => label(c, x, y, z, text, i < 2)).join(""),
          0.92,
        ),
    );
  },
  narrow: (c: Look) => {
    const names = [
      ["Network", 74, 90, 140],
      ["Front door", 199, 83, 170],
      ["Containers", 334, 89, 124],
      ["Kubernetes", 478, 87, 146],
    ] as const;
    return picture(
      c,
      720,
      930,
      0,
      topTitle,
      more(c) +
        legend(c, 46, 56, 25) +
        group(
          62,
          316,
          ground(c, 560, 180, 3) +
            glow(190, 90, 240, 90) +
            app(c, 50, 90, 0, "guestbook", book(c), 126, 92, 1.42) +
            database(c, 410, 92, 62, 122) +
            label(c, 140, 96, 168, "Your app", true, 25) +
            label(c, 410, 92, 166, "Database", true, 25),
          0.92,
        ) +
        group(
          62,
          728,
          ground(c, 560, 180, 3) +
            network(c, 14, 60) +
            door(c, 160, 72) +
            containers(c, 270, 60) +
            cluster(c, 430, 52) +
            names.map(([text, x, y, z]) => label(c, x, y, z, text, false, 22)).join(""),
          0.92,
        ),
    );
  },
};

// Step by step: a few scenes next to each other, or below each other on a narrow page -------------------------------------

type Scene = { draw: (c: Look) => string; title: string; text: readonly string[] };
const steps = (title: string, scenes: readonly Scene[]) => {
  const page = (columns: number, W: number, scale: number, big: number, small: number) => (c: Look) => {
    const lines = Math.max(...scenes.map((scene) => scene.text.length)),
      cell = (W - 40) / columns,
      high = 250 * scale,
      row = high + big * 1.5 + small * 1.42 * lines + 26;
    return picture(
      c,
      W,
      Math.ceil(Math.ceil(scenes.length / columns) * row + 24),
      0,
      title,
      more(c) +
        scenes
          .map((scene, i) => {
            const x = 20 + (i % columns) * cell,
              y = 8 + Math.floor(i / columns) * row,
              middle = x + cell / 2;
            return (
              group(middle - 134 * scale, y + 144 * scale, floor(c, 0, 0, 250, 130, 14) + scene.draw(c), scale) +
              centered(scene.title, middle, y + high + big, big, c.ink, "i6", -0.02) +
              scene.text.map((words, k) => centered(words, middle, y + high + big + (k + 1) * small * 1.42 + 5, small, quiet(c))).join("")
            );
          })
          .join(""),
    );
  };
  return {
    wide: page(scenes.length, 1280, scenes.length > 3 ? 0.86 : 1, 24, 17.5),
    narrow: scenes.length > 3 ? page(2, 720, 0.95, 29, 22.5) : page(1, 720, 1.5, 38, 29),
  };
};
const L = 14,
  M = 78,
  S = 142; // where a machine stands in a scene: left, middle, right
const pc = (c: Look, x: number, on = true) => miniPc(c, x, 24, 0, on);
const page = (c: Look, x: number, name = "shop", tone = c.blue) =>
  app(
    c,
    x + 1,
    52,
    26,
    name,
    rect(10, 26, 46, 9, tone, 2) + rect(10, 43, 84, 5, c.faint, 2) + rect(10, 55, 66, 5, c.faint, 2) + rect(10, 67, 76, 5, c.faint, 2),
    108,
    84,
    0.84,
  );
/** The place where an app is not, or not yet. */
const gap = (c: Look, x: number, z = 26) =>
  dashed(onFront(x + 1, 58, z + 71, rect(0, 0, 91, 71, "none", 2, `stroke="${c.blue}" stroke-width="1.8"`)));
/** A write: a small blue block that a machine keeps. */
const kept = (c: Look, x: number) =>
  box(c, x + 66, 76, 26, 18, 18, 18, { front: c.blue, side: c.blueSide, top: c.blueTop, edge: c.blueSide, highlight: "" });
const parcel = (c: Look, x: number) =>
  box(c, x + 18, 40, 0, 62, 50, 44) +
  onFront(x + 18, 90, 44, rect(26, 0, 10, 44, c.blueTop)) +
  onTop(x + 18, 40, 44, rect(26, 0, 10, 50, c.blue));
const padlock = (c: Look, x: number) =>
  onFront(
    x + 14,
    60,
    104,
    `<path d="M17 38V25a15 15 0 0 1 30 0V38" fill="none" stroke="${c.mid}" stroke-width="7"/>` +
      rect(5, 36, 54, 42, c.blue, 6) +
      dot(32, 53, 5.5, "#ffffff") +
      rect(29.8, 54, 4.4, 14, "#ffffff", 2),
  );
const gate = (c: Look) =>
  box(c, 86, 44, 0, 78, 22, 132) +
  onFront(
    86,
    66,
    132,
    `<path d="${doorway}" fill="${c.blue}"/><path d="M14 132V44a25 25 0 0 1 25 -25V132z" fill="${c.blueSide}"/>` +
      dot(55, 88, 3.4, "#ffffff"),
  );

const machines = steps("Machines come and go. One machine is a cloud. Others join and do the same work. One goes, and the cloud stays.", [
  { title: "One machine is a cloud", text: ["Everything runs on it"], draw: (c) => pc(c, M) + page(c, M) },
  {
    title: "Others join",
    text: ["Same program, same work"],
    draw: (c) =>
      wire(c, [
        [60, 118],
        [60, 124],
        [188, 124],
        [188, 118],
      ]) +
      pc(c, L) +
      page(c, L) +
      pc(c, S) +
      page(c, S, "wiki", c.blueTop),
  },
  { title: "One goes", text: ["The cloud stays"], draw: (c) => pc(c, L, false) + pc(c, S) + page(c, S) },
]);
const failureSteps = steps(
  "Three moments. While both machines run, a write counts once both have it. One machine drops out and requests wait. About six seconds later the other machine carries on, with everything that counted.",
  [
    {
      title: "Both have it",
      text: ["While both run, a write", "counts once both have it"],
      draw: (c) =>
        wire(c, [
          [60, 118],
          [60, 124],
          [188, 124],
          [188, 118],
        ]) +
        pc(c, L) +
        page(c, L) +
        kept(c, L) +
        pc(c, S) +
        kept(c, S),
    },
    {
      title: "One is gone",
      text: ["Requests wait. Nobody", "has to do anything"],
      draw: (c) => pc(c, L, false) + gap(c, L) + pc(c, S) + kept(c, S),
    },
    {
      title: "Six seconds later",
      text: ["The other one carries on,", "with everything that counted"],
      draw: (c) => pc(c, L, false) + pc(c, S) + page(c, S) + kept(c, S),
    },
  ],
);
const request = steps(
  "The way of a request: your machine carries it through an encrypted link. Any machine of the cloud lets in only a key it knows. The door finds the app by its name. The app answers. A write goes to a second machine first, if one is running.",
  [
    {
      title: "Your machine",
      text: ["akua carries the request", "through an encrypted link"],
      draw: (c) =>
        desk(c, 30, 14, 0, 190, 96, 60) +
        app(
          c,
          70,
          50,
          60,
          "shop.localhost",
          rect(10, 26, 46, 9, c.blue, 2) + rect(10, 43, 84, 5, c.faint, 2) + rect(10, 55, 66, 5, c.faint, 2),
          122,
          76,
          0.9,
        ),
    },
    { title: "Any machine", text: ["lets in only a key", "it knows"], draw: (c) => pc(c, M) + padlock(c, M) },
    { title: "The door", text: ["finds the app", "by its name"], draw: gate },
    {
      title: "The app",
      text: ["answers. A write goes to a", "second one first, if one runs"],
      draw: (c) =>
        wire(c, [
          [60, 118],
          [60, 124],
          [188, 124],
          [188, 118],
        ]) +
        pc(c, L) +
        page(c, L) +
        kept(c, L) +
        pc(c, S) +
        kept(c, S),
    },
  ],
);
const deploy = steps(
  "A deploy. The new version is uploaded while the old one runs. It is started once where nobody sees it. If it starts, it counts on all machines at once. If not, nothing has changed.",
  [
    {
      title: "Upload",
      text: ["The old version runs,", "nothing refers to the new one"],
      draw: (c) => pc(c, L) + page(c, L, "v1", c.lo) + parcel(c, S),
    },
    {
      title: "Rehearse",
      text: ["The new one starts once,", "where nobody sees it"],
      draw: (c) =>
        pc(c, L) +
        page(c, L, "v1", c.lo) +
        pc(c, S) +
        gap(c, S) +
        onFront(S + 1, 58, 97, centered("v2", 46, 42, 22, c.name === "light" ? c.blue : "#a9c2ff", "m")),
    },
    {
      title: "It starts",
      text: ["One write, and it counts", "on every machine"],
      draw: (c) => pc(c, L) + page(c, L, "v2") + pc(c, S) + page(c, S, "v2"),
    },
    {
      title: "It does not",
      text: ["Nothing has changed.", "The old one never stopped"],
      draw: (c) => pc(c, L) + page(c, L, "v1", c.lo) + pc(c, S) + page(c, S, "v1", c.lo),
    },
  ],
);

// A machine from the inside -----------------------------------------------------------------------------------------------

const insideTitle =
  "Every machine is the same inside: cello runs your code, akua connects, guards and starts it, the disk keeps the data, copied. Everything else stands on top as scripts.";
const inside = (W: number, H: number, x: number, y: number, scale: number, words: number) => (c: Look) => {
  const b = 380,
    h = 222,
    layers = [
      ["cello", "runs your code"],
      ["akua", "connects, guards, starts"],
      ["disk", "keeps the data, copied"],
    ] as const;
  const machine = (mx: number, readable: boolean) =>
    box(c, mx, 0, 0, b, 150, h) +
    onFront(
      mx,
      150,
      h,
      layers
        .map(([name, what], i) => {
          const top = 13 + i * 67;
          return (
            rect(13, top, b - 26, 60, c.card, 7, `stroke="${c.edge}"`) +
            (readable
              ? write(name, 32, top + 30 + words * 0.36, words, c.ink, "i6", -0.01) +
                write(what, 32 + words * 3.5, top + 30 + words * 0.33, words * 0.84, quiet(c))
              : rect(32, top + 25, 56, 10, c.faint, 5) + rect(110, top + 26, 150, 8, c.faint, 4, 'opacity=".55"'))
          );
        })
        .join(""),
    );
  const link = (from: number) => line([at(from, 150, h - 110), at(from + 90, 150, h - 110)], c.blue, 5);
  return picture(
    c,
    W,
    H,
    0,
    insideTitle,
    more(c) +
      group(
        x,
        y,
        machine(-470, false) +
          link(-90) +
          machine(470, false) +
          machine(0, true) +
          link(380) +
          app(
            c,
            22,
            70,
            h,
            "your app",
            rect(10, 26, 46, 9, c.blue, 2) + rect(10, 43, 84, 5, c.faint, 2) + rect(10, 55, 66, 5, c.faint, 2),
            122,
            76,
            0.95,
          ) +
          database(c, 196, 74, 34, 74, h) +
          box(c, 272, 60, h, 66, 20, 98) +
          onFront(272, 80, h + 98, `<path d="M13 98V38a20 20 0 0 1 40 0V98" fill="${c.blue}"/>` + dot(45, 66, 3, "#ffffff")) +
          label(c, 196, 74, h + 134, "Everything else: scripts", true, words * 0.86),
        scale,
      ),
  );
};

// For sharing: a cloud in a can, and what is in it --------------------------------------------------------------------------

/** Wraps letters around a can: `u` runs along its side, `h` is the height. */
const wrapped = (cx: number, cy: number, r: number, text: string, h: number, size: number, fill: string, font: Font, spacing = 0) => {
  const b = width(text, size, font, spacing) * 0.845;
  const q = (x = 0, y = 0) => {
    const t = (78 * Math.PI) / 180 - (x * 0.845 - b / 2) / r;
    return at(cx + r * Math.cos(t), cy + r * Math.sin(t), h - y * 0.906)
      .map(n)
      .join(" ");
  };
  const d = fonts[font]
    .getPath(text, 0, 0, size, { letterSpacing: spacing })
    .commands.map((k) =>
      k.type === "Z"
        ? "Z"
        : k.type === "C"
          ? `C${q(k.x1, k.y1)} ${q(k.x2, k.y2)} ${q(k.x, k.y)}`
          : k.type === "Q"
            ? `Q${q(k.x1, k.y1)} ${q(k.x, k.y)}`
            : k.type + q(k.x, k.y),
    )
    .join("");
  return `<path fill="${fill}" d="${d}"/>`;
};
const can = (c: Look, cx: number, cy: number, r: number, h: number) => {
  const t = (78 * Math.PI) / 180,
    [mx, my] = at(cx + r * Math.cos(t), cy + r * Math.sin(t), h * 0.9),
    [px, py] = at(cx, cy, h),
    front = cy + 20,
    thick = 16;
  const lumps = (
    [
      [36, 62, 36],
      [78, 112, 52],
      [128, 96, 42],
      [160, 62, 34],
    ] as const
  ).map(([x, z, q]) => [(x * r) / 107, (z * r) / 103, (q * r) / 107] as Circle);
  const body = outline(lumps).map(([a, b]) => at(cx - r * 0.9 + a, front, h - 40 + b));
  let edge = "";
  for (let i = 0; i <= thick; i += 2)
    edge += group(0.2514 * (thick - i), -0.481 * (thick - i), poly(body, c.cloudSide, i === thick ? c.cloudLine : "none", 6));
  return (
    poly(ring(cx + 6, cy + 34, r * 1.04, 0), c.shadow, "none", 0, `opacity="${c.shadowA}" filter="url(#near)"`) +
    band(cx, cy, r, 0, h, "url(#tin)", c.mid) +
    band(cx, cy, r + 0.6, 14, h - 14, "url(#label)") +
    band(cx, cy, r + 0.8, h * 0.24, h * 0.24 + 4, "#ffffff") +
    wrapped(cx, cy, r, "CLOUD", h * 0.47, r * 0.56, "#ffffff", "i7", -0.02) +
    wrapped(cx, cy, r, "just add machines", h * 0.345, r * 0.175, "#ffffff", "i5") +
    wrapped(cx, cy, r, "net contents: 1 program", 25 * (h / 222), r * 0.118, "#ffffff", "m") +
    dot(mx, my + r * 0.2, r * 0.27, "#ffffff") +
    shark(mx - r * 0.2, my, r * 0.4, "c") +
    poly(ring(cx, cy, r + 3, h), "url(#top)", c.mid, 1.4) +
    poly(ring(cx, cy, r - 6, h), c.blueSide, c.mid) +
    poly(ring(cx, cy, r - 6, h - 1), "url(#well)") +
    poly(body, c.glow, "none", 0, `opacity="${c.glowA}" filter="url(#halo)"`) +
    `<defs><clipPath id="open"><path d="M${n(px - 900)} ${n(py - 900)}H${n(px + 900)}V${n(py - 2)}L${ring(cx, cy, r - 6, h, -12, 168)
      .map(([a, b]) => `${n(a)} ${n(b)}`)
      .join(
        "L",
      )}L${n(px - 900)} ${n(py - 2)}z"/></clipPath></defs><g clip-path="url(#open)">${edge}${poly(body, "url(#cloud)")}${poly(body, "url(#lines)")}</g>` +
    line(ring(cx, cy, r - 6, h, -8, 164), c.name === "light" ? "#ffffff" : c.lo, 2)
  );
};
/** Like the table on the back of a package, 232 by 298. Only what is true today. */
const facts = (c: Look) => {
  const b = 232,
    m = 13,
    s = c.ink,
    last = (text: string, y: number) => write(text, b - m - width(text, 14.5, "i7"), y, 14.5, s, "i7"),
    thin = (y: number) => rect(m, y, b - 26, 0.9, s, 0, 'opacity=".45"');
  const rows = [
    ["Programs to install", "1"],
    ["Accounts to open*", "0"],
    ["Machines in charge", "0"],
    ["Public addresses", "0"],
    ["Clusters to look after", "0"],
  ] as const;
  return (
    write("Cloud facts", m, 42, 34.5, s, "i7", -0.035) +
    write("Serving size: one machine or more", m, 59, 10.6, s, "i5") +
    rect(m, 67, b - 26, 8, s) +
    rows
      .map(([what, much], i) => write(what, m, 95 + i * 23, 13, s, i ? "i5" : "i6") + last(much, 95 + i * 23) + thin(102 + i * 23))
      .join("") +
    rect(m, 200, b - 26, 5, s) +
    write("Orders lost, one switched off", m, 224, 13, s, "i6") +
    last("0", 224) +
    write("of 4,563, on two virtual machines", m, 239, 10.6, s) +
    thin(247) +
    write("* On one machine. With several you need", m, 264, 9.6, s) +
    write("a storage bucket for now.", m, 277, 9.6, s)
  );
};
const board = (c: Look, x: number, y: number, s: number) =>
  rect(x + 8, y + 26, 232 * s - 16, 298 * s - 16, c.shadow, 20, `opacity="${c.shadowA}" filter="url(#far)"`) +
  rect(x, y, 232 * s, 298 * s, c.card, 14, `stroke="${c.edge}"`) +
  group(x, y, facts(c), s);
const signed = (c: Look, x: number, y: number, s: number) =>
  shark(x, y - 34 * s, 46 * s, "m") + write("akua", x + 52 * s, y, 34 * s, c.ink, "i6", -0.03);
const some = (c: Look) =>
  floor(c, 0, 0, 640, 236) +
  glow(150, 100, 300, 130) +
  wire(c, [
    [150, 226],
    [560, 226],
    [560, 130],
  ]) +
  wire(c, [
    [424, 226],
    [424, 196],
  ]) +
  can(c, 132, 118, 104, 222) +
  rack(c, 500, 16, 0, 226, 96, 1) +
  tower(c, 408, 24, 0, 122) +
  server(c, 334, 110);

const share = {
  "can-1200x630": [
    1200,
    630,
    (c: Look) =>
      picture(
        c,
        1200,
        630,
        0,
        "Cloud. Just add machines.",
        more(c) +
          write("Cloud.", 60, 226, 84, c.ink, "i6", -0.035) +
          write("Just add", 60, 318, 84, c.soft, "i6", -0.035) +
          write("machines.", 60, 410, 84, c.soft, "i6", -0.035) +
          signed(c, 60, 560, 1) +
          group(566, 376, some(c), 0.76),
      ),
  ],
  "can-1200x1200": [
    1200,
    1200,
    (c: Look) =>
      picture(
        c,
        1200,
        1200,
        0,
        "Cloud. Just add machines.",
        more(c) +
          headline(c, 1200, ["Cloud.", "Just add machines."], 1, 118, 176) +
          group(170, 740, some(c), 1.18) +
          signed(c, 524, 1140, 1.1),
      ),
  ],
  "facts-1200x630": [
    1200,
    630,
    (c: Look) =>
      picture(
        c,
        1200,
        630,
        0,
        "Cloud facts",
        more(c) + board(c, 690, 26, 1.94) + group(206, 372, can(c, 128, 118, 116, 246), 0.88) + signed(c, 60, 584, 0.9),
      ),
  ],
  "facts-1200x1200": [
    1200,
    1200,
    (c: Look) => picture(c, 1200, 1200, 0, "Cloud facts", more(c) + board(c, 204, 48, 3.41) + signed(c, 526, 1144, 1.1)),
  ],
  "social-preview": [
    1280,
    640,
    (c: Look) =>
      picture(
        c,
        1280,
        640,
        0,
        heroTitle,
        headline(c, 1280, ["You already own a cloud. Switch it on."], 1, 58, 82).replaceAll(`fill="${c.soft}"`, `fill="${c.ink}"`) +
          group(244, 404, stage(c), 0.69),
        ".unlit{opacity:0}",
      ),
  ],
} as const;

// Write them all ------------------------------------------------------------------------------------------------------------

const pictures = {
  hero,
  failure,
  "failure-steps": failureSteps,
  "on-top": onTopOf,
  machines,
  request,
  deploy,
  inside: { wide: inside(1280, 640, 396, 418, 0.96, 24), narrow: inside(720, 780, 88, 510, 1.2, 25) },
};
const out = `${import.meta.dir}/../../docs/images`;
rmSync(out, { recursive: true, force: true });
mkdirSync(`${out}/share`, { recursive: true });
for (const [name, forms] of Object.entries(pictures))
  for (const [form, drawn] of Object.entries(forms))
    for (const look of [light, dark])
      await Bun.write(`${out}/${name}${form === "narrow" ? "-narrow" : ""}${look === dark ? "-dark" : ""}.svg`, drawn(look));
for (const [name, [wide, , drawn]] of Object.entries(share))
  await Bun.write(
    `${out}/share/${name}.png`,
    new Resvg(drawn(light).replace('rx="16"/></clipPath>', "/></clipPath>"), {
      fitTo: { mode: "width", value: wide },
      background: "#ffffff",
    })
      .render()
      .asPng(),
  );
