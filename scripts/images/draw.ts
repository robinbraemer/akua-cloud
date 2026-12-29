// Draws every picture in docs/images: `bun install && bun draw.ts`.
// One hand for all of them: identical stones are the machines, houses are what runs on them, light is on only where
// somebody is. Each picture comes for light and dark pages, and wide or narrow. Letters are drawn as paths (Inter, OFL),
// so that they look the same everywhere.
import { readFileSync } from "node:fs";
import opentype from "opentype.js";

const font = (weight: number) => {
  const file = readFileSync(`${import.meta.dir}/node_modules/@fontsource/inter/files/inter-latin-${weight}-normal.woff`);
  return opentype.parse(file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength) as ArrayBuffer);
};
const fonts = { 400: font(400), 600: font(600), 800: font(800) };

const light = {
  sky: "#f6f2ea", cloud: "#ece5d8", back: ["#d8d0c1", "#d0c7b6", "#dfd8ca"], front: ["#b9ae9b", "#c4baa8", "#aea38f"],
  off: "#c2b8a6", offFront: "#a3977f", on: "#e8730c", stone: "#2b3947", slot: "#4a5b6c", ink: "#1b252f", soft: "#5a6470",
};
const dark: typeof light = {
  sky: "#0e151d", cloud: "#17212c", back: ["#223040", "#1e2b39", "#273749"], front: ["#34485d", "#2e4054", "#3b5169"],
  off: "#2f4153", offFront: "#46607a", on: "#ffb347", stone: "#90a3b5", slot: "#647789", ink: "#f1f5f9", soft: "#a3b1bf",
};
type Look = typeof light;

let seed = 1;
const random = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
const pick = <T>(list: readonly T[]) => list[Math.floor(random() * list.length)]!;
const n = (value: number) => String(Math.round(value * 10) / 10);

const rect = (x: number, y: number, w: number, h: number, fill: string, more = "") =>
  `<rect x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}" fill="${fill}"${more && ` ${more}`}/>`;
const shape = (d: string, fill: string, more = "") => `<path d="${d}" fill="${fill}"${more && ` ${more}`}/>`;

type Weight = keyof typeof fonts;
const width = (text: string, size: number, weight: Weight = 400) => fonts[weight].getAdvanceWidth(text, size);
const write = (text: string, x: number, y: number, size: number, fill: string, weight: Weight = 400, spacing = 0) =>
  `<path fill="${fill}" d="${fonts[weight].getPath(text, x, y, size, { letterSpacing: spacing }).toPathData(1)}"/>`;
const centered = (text: string, x: number, y: number, size: number, fill: string, weight: Weight = 400) =>
  write(text, x - width(text, size, weight) / 2, y, size, fill, weight);

/** A machine. All of them look the same. `alive: false` has no light. */
const stone = (c: Look, x: number, y: number, w: number, h: number, alive = true, turn = 0) => {
  const u = h / 40;
  const body = rect(x, y, w, h, c.stone, `rx="${n(4 * u)}"`) +
    rect(x + 9 * u, y + h / 2 - 2 * u, w - 32 * u, 4 * u, c.slot, `rx="${n(2 * u)}"`) +
    `<circle cx="${n(x + w - 12 * u)}" cy="${n(y + h / 2)}" r="${n(3 * u)}" fill="${alive ? c.on : c.slot}"/>`;
  return turn ? `<g transform="rotate(${turn} ${n(x + w / 2)} ${n(y + h / 2)})">${body}</g>` : body;
};

type Roof = "flat" | "gable" | "slant" | "steps" | "mast" | "tank" | "saw";
/** A house standing on `ground`. `lit` is the share of windows with light, or the exact windows by number. */
const house = (
  c: Look, x: number, ground: number, w: number, h: number, roof: Roof,
  { fill, off = c.off, lit, pane = [4, 6], gap = [4, 6] }: {
    fill: string; off?: string; lit: number | readonly number[]; pane?: [number, number]; gap?: [number, number];
  },
) => {
  const top = ground - h, r = Math.min(w * 0.42, 16);
  let out = rect(x, top, w, h, fill);
  if (roof === "gable") out += shape(`M${n(x)} ${n(top + 0.3)}L${n(x + w / 2)} ${n(top - r)}L${n(x + w)} ${n(top + 0.3)}z`, fill);
  if (roof === "slant") out += shape(`M${n(x)} ${n(top + 0.3)}V${n(top - r)}L${n(x + w)} ${n(top + 0.3)}z`, fill);
  if (roof === "steps") out += rect(x + w * 0.18, top - r * 0.45, w * 0.64, r * 0.5, fill) + rect(x + w * 0.34, top - r * 0.9, w * 0.32, r * 0.5, fill);
  if (roof === "mast") out += rect(x + w / 2 - 0.9, top - r * 1.3, 1.8, r * 1.3, fill) + rect(x + w * 0.2, top - 3, w * 0.6, 3.2, fill);
  if (roof === "tank") out += rect(x + w * 0.3, top - r, w * 0.42, r * 0.7, fill, 'rx="1.5"') + rect(x + w * 0.36, top - r * 0.4, 1.6, r * 0.45, fill) + rect(x + w * 0.62, top - r * 0.4, 1.6, r * 0.45, fill);
  if (roof === "saw") for (let i = 0; i < 3; i++) out += shape(`M${n(x + (i * w) / 3)} ${n(top + 0.3)}V${n(top - r * 0.6)}L${n(x + ((i + 1) * w) / 3)} ${n(top + 0.3)}z`, fill);
  const columns = Math.max(1, Math.floor((w - gap[0]) / (pane[0] + gap[0])));
  const rows = Math.max(0, Math.floor((h - gap[1] * 1.6) / (pane[1] + gap[1])));
  const left = x + (w - columns * pane[0] - (columns - 1) * gap[0]) / 2;
  let dim = "", bright = "";
  for (let i = 0; i < rows * columns; i++) {
    const on = typeof lit === "number" ? random() < lit : lit.includes(i);
    const px = left + (i % columns) * (pane[0] + gap[0]), py = top + gap[1] + Math.floor(i / columns) * (pane[1] + gap[1]);
    const d = `M${n(px)} ${n(py)}h${pane[0]}v${pane[1]}h-${pane[0]}z`;
    if (on) bright += d; else dim += d;
  }
  return out + (dim && shape(dim, off)) + (bright && shape(bright, c.on));
};

const page = (c: Look, w: number, h: number, title: string, body: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${n(w)} ${n(h)}" width="${n(w)}" height="${n(h)}" role="img" aria-labelledby="t"><title id="t">${title}</title>${rect(0, 0, w, h, c.sky, 'rx="12"')}${body}</svg>\n`;

// The picture at the very top -------------------------------------------------------------------------------------------

/** A city whose roofs together are a cloud, `size` times 700 by 330, its lower left corner at `left`, `ground`. */
const city = (c: Look, left: number, ground: number, size: number) => {
  const bumps = [[84, 46, 76], [214, 126, 98], [386, 178, 138], [556, 110, 104], [646, 42, 66]] as const;
  const edge = (x: number) => Math.max(0, ...bumps.map(([m, y, r]) => (Math.abs(x - m) < r ? y + Math.sqrt(r * r - (x - m) ** 2) : 0)));
  seed = 23;
  let out = "";
  for (const [m, y, r] of bumps) out += `<circle cx="${m}" cy="${-y}" r="${r}" fill="${c.cloud}"/>` + rect(m - r, -y, 2 * r, y, c.cloud);
  out += rect(60, -60, 620, 60, c.cloud);
  let last: Roof = "flat";
  for (let x = 16; x < 700;) {
    const w = pick([16, 20, 24, 24, 30, 34]);
    let roof = pick(["flat", "flat", "gable", "slant", "steps", "mast", "tank"] as const);
    if (roof === last && roof !== "flat") roof = "flat";
    last = roof;
    const room = Math.min(edge(x), edge(x + w / 2), edge(x + w)) - (roof === "flat" ? 9 : 9 + Math.min(w * 0.42, 16) * 0.75);
    if (room > 34) out += house(c, x, 0, w, room, roof, { fill: pick(c.back), lit: 0.035 });
    x += w + 1.5;
  }
  for (let x = 34; x < 668;) {
    const w = pick([34, 42, 50, 58]);
    const most = Math.min(edge(x), edge(x + w)) * 0.55;
    const h = Math.min(most, pick([44, 58, 72, 92, 112]));
    if (h > 30 && x + w < 700) out += house(c, x, 0, w, h, pick(["gable", "flat", "saw", "steps", "slant", "tank", "gable"] as const), { fill: pick(c.front), off: c.offFront, lit: 0.1, pane: [5, 7], gap: [5, 7] });
    x += w + pick([3, 3, 12, 24]);
  }
  return `<g transform="translate(${n(left)} ${n(ground)}) scale(${size})">${out}</g>`;
};

/** The base under it. The stone number `gone` has just dropped out. */
const base = (c: Look, w: number, ground: number, step: number, h: number, gone: number) => {
  let out = "";
  for (let i = 0; i * step < w; i++) if (i !== gone) out += stone(c, i * step + 2, ground, step - 4, h);
  const x = gone * step + 2, y = ground + h * 1.75, m = h / 40;
  for (const [dx, long] of [[0.26, 16], [0.52, 24], [0.78, 13]] as const)
    out += rect(x + (step - 4) * dx, ground + h * 0.55, 2.4 * m, long * m, c.soft, 'rx="1.2" opacity=".55"');
  return out + stone(c, x + 7 * m, y, step - 4, h, false, 16);
};

const slogan = ["Any machine becomes the cloud.", "Everything else is a script."];
const heroTitle = "akua. Any machine becomes the cloud. Everything else is a script. A city whose roofs form a cloud stands on a row of identical stones. One stone has dropped out, and nothing has fallen over. Few windows are lit.";
const hero = {
  wide: (c: Look) => page(c, 1280, 560, heroTitle,
    city(c, 546, 404, 1) + base(c, 1280, 404, 80, 40, 11) +
    write("akua", 60, 214, 116, c.ink, 800, -0.045) + slogan.map((line, i) => write(line, 66, 272 + i * 40, 28, c.soft, 400)).join("")),
  narrow: (c: Look) => page(c, 640, 740, heroTitle,
    write("akua", 38, 138, 124, c.ink, 800, -0.045) + slogan.map((line, i) => write(line, 44, 200 + i * 49, 35, c.soft, 400)).join("") +
    city(c, 12, 590, 0.88) + base(c, 640, 590, 80, 40, 4)),
};

// The other pictures: a few scenes next to each other, or below each other on a narrow page ------------------------------

type Scene = { draw: (c: Look, x: number, ground: number, w: number) => string; title: string; text: readonly string[] };
const strip = (title: string, scenes: readonly Scene[], sceneHeight = 124) => {
  const lines = Math.max(...scenes.map((s) => s.text.length));
  const layout = (c: Look, columns: number, cell: number, title_: number, small: number) => {
    const row = sceneHeight + 72 + lines * small * 1.4 + 26, w = columns * cell + 24;
    const body = scenes.map((s, i) => {
      const x = 12 + (i % columns) * cell, y = Math.floor(i / columns) * row + sceneHeight + 16;
      return s.draw(c, x, y, cell) + centered(s.title, x + cell / 2, y + 72 + title_ * 0.2, title_, c.ink, 600) +
        s.text.map((line, k) => centered(line, x + cell / 2, y + 74 + title_ * 0.2 + (k + 1) * small * 1.42, small, c.soft)).join("");
    }).join("");
    return page(c, w, Math.ceil(scenes.length / columns) * row + 18, title, body);
  };
  return {
    wide: (c: Look) => layout(c, scenes.length, 880 / scenes.length, scenes.length > 4 ? 15 : 17, scenes.length > 4 ? 13 : 14),
    narrow: (c: Look) => (scenes.length > 4 ? layout(c, 2, 200, 19, 16) : layout(c, 1, 400, 22, 18)),
  };
};

const SW = 76, SH = 30; // a stone in a scene
/** `count` stones in the middle of a scene; returns their left edges too. */
const row = (x: number, w: number, count: number) => Array.from({ length: count }, (_, i) => x + w / 2 - (count * (SW + 4) - 4) / 2 + i * (SW + 4));
const app = (c: Look, middle: number, ground: number, on: boolean, h = 74) =>
  house(c, middle - 25, ground, 50, h, "gable", { fill: c.front[0]!, off: c.offFront, lit: on ? [1, 5, 6] : [], pane: [7, 9], gap: [7, 8] });
/** A confirmed write, lying in a stone. */
const mark = (c: Look, x: number, ground: number) => rect(x + SW / 2 - 5, ground + SH / 2 - 5, 10, 10, c.on, 'rx="2"');
const sketch = (c: Look, middle: number, ground: number, h = 74) => {
  const x = middle - 25, top = ground - h;
  return `<path d="M${n(x)} ${n(ground)}V${n(top)}L${n(middle)} ${n(top - 16)}L${n(x + 50)} ${n(top)}V${n(ground)}" fill="none" stroke="${c.soft}" stroke-width="1.8" stroke-dasharray="4 4"/>`;
};

const failure = strip("Three moments. Every write is on two machines. One machine drops out and requests wait. About six seconds later the other machine continues with every confirmed write.", [
  { title: "Both have it", text: ["Every write is on two machines", "before it counts"], draw: (c, x, g, w) => { const [a, b] = row(x, w, 2) as [number, number]; return app(c, a + SW / 2, g, true) + stone(c, a, g, SW, SH) + stone(c, b, g, SW, SH) + mark(c, a, g) + mark(c, b, g); } },
  { title: "One is gone", text: ["Requests wait. Nobody", "has to do anything"], draw: (c, x, g, w) => { const [a, b] = row(x, w, 2) as [number, number]; return sketch(c, a + SW / 2, g) + stone(c, a - 12, g + 11, SW, SH, false, -13) + stone(c, b, g, SW, SH) + mark(c, b, g); } },
  { title: "Six seconds later", text: ["The other one carries on,", "with everything that counted"], draw: (c, x, g, w) => { const [, b] = row(x, w, 2) as [number, number]; return app(c, b + SW / 2, g, true) + stone(c, b, g, SW, SH) + mark(c, b, g); } },
]);

const machines = strip("Machines come and go. One machine is a cloud. Another one joins. One goes, and the cloud stays.", [
  { title: "One machine is a cloud", text: ["Everything runs on it"], draw: (c, x, g, w) => { const [a] = row(x, w, 1) as [number]; return app(c, a + SW / 2, g, true) + stone(c, a, g, SW, SH); } },
  { title: "Others join", text: ["Same program, same work"], draw: (c, x, g, w) => { const s = row(x, w, 3); return app(c, s[0]! + SW / 2, g, true) + house(c, s[1]! + 14, g, 48, 100, "mast", { fill: c.front[1]!, off: c.offFront, lit: [4, 9], pane: [7, 9], gap: [7, 8] }) + house(c, s[2]! + 8, g, 60, 56, "saw", { fill: c.front[2]!, off: c.offFront, lit: [2], pane: [7, 9], gap: [7, 8] }) + s.map((a) => stone(c, a, g, SW, SH)).join(""); } },
  { title: "One goes", text: ["The cloud stays"], draw: (c, x, g, w) => { const s = row(x, w, 3); return app(c, s[1]! + SW / 2 - 14, g, true, 74) + house(c, s[2]! - 22, g, 48, 100, "mast", { fill: c.front[1]!, off: c.offFront, lit: [4, 9], pane: [7, 9], gap: [7, 8] }) + house(c, s[2]! + 30, g, 46, 56, "saw", { fill: c.front[2]!, off: c.offFront, lit: [1], pane: [7, 9], gap: [7, 8] }) + stone(c, s[0]! - 12, g + 13, SW, SH, false, -14) + stone(c, s[1]!, g, SW, SH) + stone(c, s[2]!, g, SW, SH); } },
]);

const street = (c: Look, x: number, ground: number, w: number) => stone(c, x + 2, ground, w - 4, SH);
const top = strip("What can stand on the base: your app, a database, a private network, a front door, containers, a whole Kubernetes cluster. Each is a building on the same row of identical stones.", [
  { title: "Your app", text: [], draw: (c, x, g, w) => { const m = x + w / 2; let awning = ""; for (let i = 0; i < 6; i++) awning += rect(m - 36 + i * 12, g - 44, 12, 11, i % 2 ? c.sky : c.on); return rect(m - 32, g - 78, 64, 78, c.front[0]!) + awning + rect(m - 24, g - 26, 22, 18, c.on) + rect(m + 8, g - 26, 14, 26, c.offFront) + rect(m - 24, g - 66, 10, 12, c.offFront) + rect(m - 5, g - 66, 10, 12, c.on) + rect(m + 14, g - 66, 10, 12, c.offFront) + street(c, x, g, w); } },
  { title: "A database", text: [], draw: (c, x, g, w) => { const m = x + w / 2; let out = rect(m - 34, g - 92, 68, 92, c.front[1]!, 'rx="6"') + `<ellipse cx="${n(m)}" cy="${g - 92}" rx="34" ry="11" fill="${c.front[2]}"/>`; for (const y of [66, 40, 14]) out += `<path d="M${n(m - 34)} ${g - y}q34 14 68 0" fill="none" stroke="${c.offFront}" stroke-width="3"/>`; return out + rect(m + 14, g - 50, 9, 9, c.on, 'rx="1.5"') + street(c, x, g, w); } },
  { title: "A private network", text: [], draw: (c, x, g, w) => { const m = x + w / 2, o = { off: c.offFront, pane: [6, 8] as [number, number], gap: [6, 8] as [number, number] }; return house(c, m - 50, g, 34, 84, "flat", { fill: c.front[2]!, lit: [2], ...o }) + house(c, m + 16, g, 34, 100, "slant", { fill: c.front[0]!, lit: [5], ...o }) + rect(m - 16, g - 62, 32, 13, c.front[1]!) + rect(m - 10, g - 58, 20, 5, c.on) + street(c, x, g, w); } },
  { title: "A front door", text: [], draw: (c, x, g, w) => { const m = x + w / 2; return shape(`M${n(m - 44)} ${g}V${g - 62}A44 44 0 0 1 ${n(m + 44)} ${g - 62}V${g}z`, c.front[0]!) + shape(`M${n(m - 25)} ${g}V${g - 52}A25 25 0 0 1 ${n(m + 25)} ${g - 52}V${g}z`, c.offFront) + shape(`M${n(m - 25)} ${g}V${g - 52}A25 25 0 0 1 ${n(m)} ${g - 77}V${g}z`, c.on) + street(c, x, g, w); } },
  { title: "Containers", text: [], draw: (c, x, g, w) => { const m = x + w / 2; const box = (bx: number, by: number, fill: string, on = false) => { let s = rect(bx, by, 52, 25, fill, 'rx="1.5"'); for (let i = 0; i < 5; i++) s += rect(bx + 7 + i * 9, by + 5, 2.5, 15, on && i === 2 ? c.on : c.offFront); return s; }; return box(m - 54, g - 25, c.front[0]!) + box(m + 2, g - 25, c.front[2]!, true) + box(m - 28, g - 52, c.front[1]!) + box(m - 40, g - 79, c.front[0]!, true) + street(c, x, g, w); } },
  { title: "Kubernetes", text: [], draw: (c, x, g, w) => { const m = x + w / 2, o = { off: c.offFront, pane: [4, 6] as [number, number], gap: [4, 6] as [number, number] }; let out = ""; ([[-52, 58, "flat"], [-35, 88, "mast"], [-18, 70, "gable"], [-1, 110, "steps"], [16, 82, "flat"], [33, 62, "slant"]] as const).forEach(([dx, h, roof], i) => { out += house(c, m + dx, g - 12, 16, h, roof, { fill: c.front[i % 3]!, lit: [i + 1], ...o }); }); return out + rect(m - 60, g - 12, 118, 12, c.front[2]!, 'rx="2"') + street(c, x, g, w); } },
], 142);

const request = strip("The way of a request: from your machine through an encrypted connection to any machine of the cloud, through the door to the app. A write counts once a second machine has it.", [
  { title: "Your machine", text: ["akua carries the request", "through an encrypted link"], draw: (c, x, g, w) => { const m = x + w / 2; return rect(m - 42, g - 78, 84, 64, c.front[0]!, 'rx="5"') + rect(m - 37, g - 64, 74, 45, c.sky, 'rx="2"') + [0, 1, 2].map((i) => `<circle cx="${n(m - 34 + i * 7)}" cy="${g - 71}" r="2" fill="${c.offFront}"/>`).join("") + rect(m - 29, g - 55, 28, 6, c.on) + rect(m - 29, g - 43, 52, 4, c.offFront) + rect(m - 29, g - 33, 40, 4, c.offFront) + stone(c, m - SW / 2, g, SW, SH) + (w < 300 ? rect(m + SW / 2, g + SH / 2 - 1.5, w / 2 - SW / 2, 3, c.on) : ""); } },
  { title: "Any machine", text: ["lets in only a key", "it knows"], draw: (c, x, g, w) => { const m = x + w / 2; return (w < 300 ? rect(x, g + SH / 2 - 1.5, w / 2, 3, c.on) : "") + `<path d="M${n(m - 13)} ${g - 38}v-12a13 13 0 0 1 26 0v12" fill="none" stroke="${c.front[2]}" stroke-width="6"/>` + rect(m - 22, g - 40, 44, 34, c.front[0]!, 'rx="4"') + `<circle cx="${n(m)}" cy="${g - 26}" r="4.5" fill="${c.on}"/>` + rect(m - 1.8, g - 25, 3.6, 11, c.on) + stone(c, m - SW / 2, g, SW, SH); } },
  { title: "The door", text: ["finds the app", "by its name"], draw: (c, x, g, w) => { const m = x + w / 2; return shape(`M${n(m - 32)} ${g}V${g - 46}A32 32 0 0 1 ${n(m + 32)} ${g - 46}V${g}z`, c.front[0]!) + shape(`M${n(m - 18)} ${g}V${g - 40}A18 18 0 0 1 ${n(m + 18)} ${g - 40}V${g}z`, c.offFront) + shape(`M${n(m - 18)} ${g}V${g - 40}A18 18 0 0 1 ${n(m)} ${g - 58}V${g}z`, c.on) + stone(c, m - SW / 2, g, SW, SH); } },
  { title: "The app", text: ["answers. A write counts once", "a second machine has it"], draw: (c, x, g, w) => { const [a, b] = row(x, w, 2) as [number, number]; return app(c, a + SW / 2, g, true) + stone(c, a, g, SW, SH) + stone(c, b, g, SW, SH) + mark(c, a, g) + mark(c, b, g); } },
], 116);

const deploy = strip("A deploy. The new version is uploaded while the old one runs. It is started once where nobody sees it. If it starts, it counts on all machines at once. If not, nothing has changed.", [
  { title: "Upload", text: ["The old version runs,", "nothing refers to the new one"], draw: (c, x, g, w) => { const [a, b] = row(x, w, 2) as [number, number], p = b + SW / 2 - 18; return app(c, a + SW / 2, g, true) + rect(p, g - 28, 36, 28, c.front[1]!, 'rx="2"') + rect(p + 15, g - 28, 6, 28, c.offFront) + rect(p, g - 21, 36, 3, c.offFront) + stone(c, a, g, SW * 2 + 4, SH); } },
  { title: "Rehearse", text: ["The new one starts once,", "where nobody sees it"], draw: (c, x, g, w) => { const [a, b] = row(x, w, 2) as [number, number]; return app(c, a + SW / 2, g, true) + sketch(c, b + SW / 2, g, 96) + rect(b + SW / 2 - 4, g - 60, 8, 10, c.on) + stone(c, a, g, SW * 2 + 4, SH); } },
  { title: "It starts", text: ["One write, and it counts", "on every machine"], draw: (c, x, g, w) => { const s = row(x, w, 2); return s.map((a) => house(c, a + 13, g, 50, 96, "gable", { fill: c.front[1]!, off: c.offFront, lit: [2, 4, 7], pane: [7, 9], gap: [7, 8] }) + stone(c, a, g, SW, SH)).join(""); } },
  { title: "It does not", text: ["Nothing has changed.", "The old one never stopped"], draw: (c, x, g, w) => { const s = row(x, w, 2); return s.map((a) => app(c, a + SW / 2, g, true) + stone(c, a, g, SW, SH)).join(""); } },
], 126);

// The base from the inside -----------------------------------------------------------------------------------------------

const layers = [["cello", "runs your code"], ["akua", "connects, guards, starts"], ["disk", "keeps the data, copied"]] as const;
const inside = (narrow: boolean) => (c: Look) => {
  const W = narrow ? 424 : 904, H = narrow ? 520 : 400, ground = narrow ? 210 : 180, big = narrow ? 330 : 300, tall = narrow ? 230 : 162, gap = 26;
  const middle = W / 2 - big / 2, size = narrow ? 21 : 17, small = narrow ? 17 : 14.5;
  const machine = (x: number, words: boolean) => {
    let out = rect(x, ground, big, tall, c.stone, 'rx="10"');
    layers.forEach(([name, what], i) => {
      const y = ground + 10 + (i * (tall - 14)) / 3, h = (tall - 14) / 3 - 6;
      out += rect(x + 10, y, big - 20, h, c.sky, 'rx="5"');
      if (words) out += write(name, x + 24, y + h / 2 + size * 0.35, size, c.ink, 600) + write(what, x + (narrow ? 88 : 86), y + h / 2 + small * 0.35, small, c.soft);
      else out += rect(x + 24, y + h / 2 - 3, 40, 6, c.slot, 'rx="3"') + rect(x + 86, y + h / 2 - 3, 110, 6, c.cloud, 'rx="3"');
      if (i === 2) out += rect(x + big - 34, y + h / 2 - 5, 10, 10, c.on, 'rx="2"');
    });
    return out;
  };
  const link = ground + 10 + (tall - 14) / 3 + ((tall - 14) / 3 - 6) / 2 - 1.5;
  seed = 5;
  let houses = "";
  for (let x = middle + 14; x < middle + big - 40;) { const w = Math.min(pick([30, 38, 46]), middle + big - 12 - x); houses += house(c, x, ground, w, pick([40, 56, 74, 92]), pick(["gable", "flat", "steps", "saw", "mast", "slant"] as const), { fill: pick(c.front), off: c.offFront, lit: 0.12, pane: [5, 7], gap: [5, 7] }); x += w + 5; }
  const all = "Everything else: scripts";
  return page(c, W, H, "The base from the inside. Every machine is the same: cello runs your code, akua connects, guards and starts it, the disk keeps the data, copied to another machine. Everything else stands on top as scripts.",
    centered(all, W / 2, narrow ? 48 : 38, size, c.ink, 600) + houses +
    rect(0, link, W, 3, c.on) +
    machine(middle - big - gap, false) + machine(middle + big + gap, false) + machine(middle, true) +
    centered(narrow ? "Every machine is the same." : "Every machine is the same. Any of them may go.", W / 2, ground + tall + (narrow ? 38 : 36), small + 0.5, c.soft));
};

const pictures = { hero, failure, machines, "on-top": top, request, deploy, inside: { wide: inside(false), narrow: inside(true) } };
const out = `${import.meta.dir}/../../docs/images`;
for (const [name, picture] of Object.entries(pictures))
  for (const [form, drawn] of Object.entries(picture))
    for (const [mode, look] of Object.entries({ light, dark }))
      await Bun.write(`${out}/${name}${form === "narrow" ? "-narrow" : ""}${mode === "dark" ? "-dark" : ""}.svg`, drawn(look));
