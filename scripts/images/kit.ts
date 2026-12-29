// The tools for our pictures: colours, letters, projection, machines, clouds. The pictures themselves are in draw.ts.
// Letters are outlines of Inter and Geist Mono (both OFL), so that they look the same everywhere.
import { readFileSync } from "node:fs";
import opentype from "opentype.js";

const load = (pack: string, file: string) => {
  const b = readFileSync(`${import.meta.dir}/node_modules/@fontsource/${pack}/files/${file}`);
  return opentype.parse(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer);
};
export const fonts = {
  i4: load("inter", "inter-latin-400-normal.woff"),
  i5: load("inter", "inter-latin-500-normal.woff"),
  i6: load("inter", "inter-latin-600-normal.woff"),
  i7: load("inter", "inter-latin-700-normal.woff"),
  m: load("geist-mono", "geist-mono-latin-400-normal.woff"),
};
export type Font = keyof typeof fonts;

export const light = {
  name: "light",
  ink: "#1c1d1f",
  soft: "#6f7988",
  wash: "#dfe7fd",
  stripe: "rgba(21,86,240,.05)",
  paper: "#ffffff",
  front: ["#f6f7f9", "#e3e7ee"],
  side: ["#d5dbe6", "#c3ccdb"],
  top: ["#ffffff", "#f1f4f9"],
  floor: ["#ffffff", "#eef2fb"],
  floorFront: ["#e6ebf5", "#d3dbeb"],
  hi: "#2e3238",
  mid: "#7c8695",
  lo: "#a3acb8",
  faint: "#cad0d9",
  glass: ["#23272f", "#101318"],
  glassLine: "#3a414d",
  glassText: "#dfe5ef",
  blue: "#1556f0",
  blueTop: "#4a7ffa",
  blueSide: "#0f43bd",
  blueText: "#ffffff",
  ok: "#16b35c",
  card: "#ffffff",
  edge: "#cad0d9",
  shadow: "#27407f",
  shadowA: 0.26,
  cloud: ["#ffffff", "#b4cafd"],
  cloudSide: "#1556f0",
  cloudLine: "#1556f0",
  glow: "#1556f0",
  glowA: 0.3,
  wood: ["#ffffff", "#eef1f6"],
};
export const dark: typeof light = {
  name: "dark",
  ink: "#fafafb",
  soft: "#8f99a8",
  wash: "#151d38",
  stripe: "rgba(143,177,255,.05)",
  paper: "#24262b",
  front: ["#33363e", "#25282f"],
  side: ["#1f2229", "#181a20"],
  top: ["#4a4f5a", "#3c404a"],
  floor: ["#262a35", "#1d2029"],
  floorFront: ["#1a1d25", "#14161c"],
  hi: "#e6e7ea",
  mid: "#6e7583",
  lo: "#666d7a",
  faint: "#474c57",
  glass: ["#0c0e12", "#07080a"],
  glassLine: "#2b303a",
  glassText: "#cfd6e2",
  blue: "#2f6bff",
  blueTop: "#5b8cff",
  blueSide: "#1c47b5",
  blueText: "#ffffff",
  ok: "#3fdc8a",
  card: "#1d1f24",
  edge: "#474c57",
  shadow: "#000000",
  shadowA: 0.55,
  cloud: ["#1b2a5c", "#2c5be0"],
  cloudSide: "#7ea4ff",
  cloudLine: "#8fb1ff",
  glow: "#3f78ff",
  glowA: 0.75,
  wood: ["#4a4f5a", "#3c404a"],
};
export type Look = typeof light;

export const n = (v: number) => String(Math.round(v * 10) / 10);
export const width = (t: string, g: number, s: Font, sp = 0) => fonts[s].getAdvanceWidth(t, g) + sp * g * t.length;
export const write = (t: string, x: number, y: number, g: number, f: string, s: Font = "i4", sp = 0) =>
  `<path fill="${f}" d="${fonts[s].getPath(t, x, y, g, { letterSpacing: sp }).toPathData(2)}"/>`;
export const centered = (t: string, x: number, y: number, g: number, f: string, s: Font = "i4", sp = 0) =>
  write(t, x - width(t, g, s, sp) / 2, y, g, f, s, sp);

// The projection, seen from 24 degrees above: x goes right, y towards the viewer, z up.
export type Point = readonly [number, number];
export const at = (x: number, y: number, z = 0): Point => [1.1825 * x - 0.2514 * y, 0.1022 * x + 0.481 * y - 1.1044 * z];
export const path = (p: readonly Point[], closed = true) => `M${p.map(([a, b]) => `${n(a)} ${n(b)}`).join("L")}${closed ? "z" : ""}`;
export const poly = (p: readonly Point[], f: string, s = "none", w = 1, m = "") =>
  `<path d="${path(p)}" fill="${f}" stroke="${s}" stroke-width="${w}" stroke-linejoin="round" ${m}/>`;
export const line = (p: readonly Point[], s: string, w = 1, m = "") =>
  `<path d="${path(p, false)}" fill="none" stroke="${s}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" ${m}/>`;
export const rect = (x: number, y: number, b: number, h: number, f: string, r = 0, m = "") =>
  `<rect x="${n(x)}" y="${n(y)}" width="${n(b)}" height="${n(h)}" fill="${f}" rx="${r}" ${m}/>`;
export const dot = (x: number, y: number, r: number, f: string, m = "") =>
  `<circle cx="${n(x)}" cy="${n(y)}" r="${n(r)}" fill="${f}" ${m}/>`;
export const group = (x: number, y: number, content: string, s = 1, k = "") =>
  `<g transform="translate(${n(x)} ${n(y)})${s === 1 ? "" : ` scale(${s})`}"${k && ` class="${k}"`}>${content}</g>`;

/** Draws flat on the front of something, or on its top. The origin is the upper left corner of that side. */
export const onFront = (x: number, y: number, z: number, i: string) => {
  const [a, b] = at(x, y, z);
  return `<g transform="matrix(1.1825 .1022 0 1.1044 ${n(a)} ${n(b)})">${i}</g>`;
};
export const onTop = (x: number, y: number, z: number, i: string) => {
  const [a, b] = at(x, y, z);
  return `<g transform="matrix(1.1825 .1022 -.2514 .481 ${n(a)} ${n(b)})">${i}</g>`;
};

type Finish = { top?: string; front?: string; side?: string; edge?: string; highlight?: string };
/** A box: its lower left corner at the back, then its size to the right, towards the viewer and up. */
export const box = (c: Look, x: number, y: number, z: number, b: number, t: number, h: number, o: Finish = {}) => {
  const r = o.edge ?? c.mid;
  return (
    poly([at(x, y + t, z), at(x + b, y + t, z), at(x + b, y + t, z + h), at(x, y + t, z + h)], o.front ?? "url(#front)", r) +
    poly([at(x + b, y + t, z), at(x + b, y, z), at(x + b, y, z + h), at(x + b, y + t, z + h)], o.side ?? "url(#side)", r) +
    poly([at(x, y, z + h), at(x + b, y, z + h), at(x + b, y + t, z + h), at(x, y + t, z + h)], o.top ?? "url(#top)", r) +
    (o.highlight === ""
      ? ""
      : line(
          [at(x + 1.2, y + t, z + h - 1.7), at(x + b, y + t, z + h - 1.7), at(x + b, y + 1.5, z + h - 1.7)],
          o.highlight ?? (c.name === "light" ? "#ffffff" : "#7d8596"),
          1.2,
        ))
  );
};
/** Shadows fall towards the viewer, because the light comes from the cloud at the back. */
export const shadow = (c: Look, x: number, y: number, b: number, t: number, z = 0, long = 46) =>
  poly(
    [at(x + 2, y + t * 0.5, z), at(x + b + 5, y + t * 0.5, z), at(x + b + 12, y + t + long, z), at(x + 6, y + t + long, z)],
    c.shadow,
    "none",
    0,
    `opacity="${c.shadowA}" filter="url(#near)"`,
  );

const mark = readFileSync(`${import.meta.dir}/mark.svg`, "utf8");
/** The Akua mark, unchanged. `id` keeps its gradients apart when a picture has it twice. */
export const shark = (x: number, y: number, h: number, id: string) =>
  `<svg x="${n(x)}" y="${n(y)}" width="${n(h)}" height="${n(h)}" viewBox="0 0 258.28 258.28" overflow="hidden">${mark
    .replace(/^[\s\S]*?<svg[^>]*>/, "")
    .replace(/<\/svg>\s*$/, "")
    .replace(/cls-/g, `${id}c-`)
    .replace(/Unbenannter_Verlauf_/g, `${id}v-`)}</svg>`;

// Machines ----------------------------------------------------------------------------------------------------------------
export const led = (c: Look, x: number, y: number, on = true, r = 2.6) =>
  on ? dot(x, y, r * 2.4, c.ok, `opacity=".25"`) + dot(x, y, r, c.ok) : dot(x, y, r, c.lo, `opacity=".6"`);
export const badge = (c: Look, x: number, y: number, g = 1) =>
  `<g transform="translate(${x} ${y}) scale(${g})">${rect(0, 0, 40, 14, c.blue, 3)}${write("akua", 7.4, 10, 9.6, "#ffffff", "m")}</g>`;
export const miniPc = (c: Look, x: number, y: number, z = 0, on = true) =>
  (z ? "" : shadow(c, x, y, 92, 84)) +
  box(c, x, y, z, 92, 84, 26) +
  onFront(
    x,
    y + 84,
    z + 26,
    (on ? badge(c, 7, 6) : rect(7, 6, 40, 14, c.faint, 3) + write("akua", 14.4, 16, 9.6, c.mid, "m")) +
      rect(55, 10, 9, 5, "url(#glass)", 1) +
      rect(68, 10, 9, 5, "url(#glass)", 1) +
      led(c, 84.5, 12.8, on),
  ) +
  onTop(x, y, z + 26, dot(46, 42, 21, "none", `stroke="${c.lo}" stroke-width="1" opacity=".7"`));
export const tower = (c: Look, x: number, y: number, z = 0, h = 128) => {
  let v = "";
  for (let i = 0; i < (h > 100 ? 6 : 3); i++) v += rect(11, h - (h > 100 ? 48 : 22) + i * 6.4, 42, 2.4, c.lo, 1.2);
  return (
    shadow(c, x, y, 64, 116, z) +
    box(c, x, y, z, 64, 116, h) +
    onFront(
      x,
      y + 116,
      z + h,
      rect(9, 9, 46, 12, "url(#glass)", 2) +
        (h > 100 ? rect(9, 26, 46, 5, c.faint, 1.5) : "") +
        badge(c, 9, h > 100 ? 42 : 34) +
        led(c, 52, h > 100 ? 66 : 26) +
        v,
    )
  );
};
export const server = (c: Look, x: number, y: number, z = 0, on = true) => {
  let v = "";
  for (let i = 0; i < 5; i++)
    v +=
      rect(57 + i * 21, 7, 17.5, 26, "url(#glass)", 2) +
      rect(60.5 + i * 21, 27, 10.5, 1.6, c.glassText, 0.8, `opacity=".5"`) +
      dot(63 + i * 21, 11.5, 1.3, on ? c.ok : c.lo);
  return (
    (z ? "" : shadow(c, x, y, 176, 110)) +
    box(c, x, y, z, 176, 110, 40) +
    onFront(
      x,
      y + 110,
      z + 40,
      (on ? badge(c, 9, 13) : rect(9, 13, 40, 14, c.faint, 3) + write("akua", 16.4, 23, 9.6, c.mid, "m")) + v + led(c, 168, 20, on),
    )
  );
};
/** A rack full of servers. `seed` varies what their fronts look like. */
export const rack = (c: Look, x: number, y: number, z = 0, h = 226, deep = 96, seed = 0) => {
  const b = 108,
    rows = Math.floor((h - 18) / 19),
    step = (h - 21) / rows;
  let v = rect(5, 5, b - 10, h - 13, "url(#glass)", 3) + rect(5, 5, b - 10, h - 13, "url(#shine)", 3);
  for (let i = 0; i < rows; i++) {
    const yy = 9.5 + i * step,
      kind = (i * 5 + seed * 3) % 4;
    v +=
      rect(10, yy, b - 20, 15.5, c.glassLine, 1.8, `opacity=".75"`) +
      `<g transform="translate(13 ${yy + 3.2}) scale(.64)">${rect(0, 0, 40, 14, c.blue, 3)}${write("akua", 7.4, 10, 9.6, "#ffffff", "m")}</g>`;
    if (kind === 0) for (let k = 0; k < 6; k++) v += rect(45 + k * 6.6, yy + 3.4, 4.6, 8.6, c.glass[1]!, 0.8);
    else if (kind === 1)
      v += rect(45, yy + 4.5, 38, 1.4, c.glassText, 0.7, `opacity=".32"`) + rect(45, yy + 9, 27, 1.4, c.glassText, 0.7, `opacity=".32"`);
    else if (kind === 2) for (let k = 0; k < 9; k++) v += dot(47 + k * 4.4, yy + 7.7, 1.2, c.glassText, `opacity=".35"`);
    else for (let k = 0; k < 3; k++) v += rect(45 + k * 13, yy + 3.4, 11, 8.6, c.glass[1]!, 0.8);
    v += dot(b - 15.5, yy + 7.7, 3.8, c.ok, `opacity=".22"`) + dot(b - 15.5, yy + 7.7, 1.8, c.ok);
  }
  return (
    shadow(c, x, y, b, deep, z, 40) +
    box(c, x, y, z, b, deep, h) +
    onFront(x, y + deep, z + h, v) +
    onTop(
      x,
      y,
      z + h,
      rect(24, 22, b - 48, deep - 44, "none", 6, `stroke="${c.lo}" opacity=".7"`) +
        [0, 1, 2, 3].map((i) => rect(34, 32 + i * 9, b - 68, 2, c.lo, 1, `opacity=".6"`)).join(""),
    )
  );
};
export const desk = (c: Look, x: number, y: number, z: number, b: number, t: number, h: number) => {
  const leg = (a: number, d: number) => box(c, x + a, y + d, z, 6, 6, h - 7, { highlight: "" });
  return (
    shadow(c, x, y, b, t, z, 20) +
    leg(5, 5) +
    leg(b - 11, 5) +
    leg(5, t - 11) +
    leg(b - 11, t - 11) +
    box(c, x, y, z + h - 7, b, t, 7, { top: "url(#wood)" })
  );
};
export const mug = (c: Look, x: number, y: number, z = 0) => {
  const [a, b] = at(x, y, z);
  const o = `stroke="${c.mid}"`;
  return `<g transform="translate(${n(a)} ${n(b)}) scale(.72)"><path d="M15 -22c14 -3 14 17 0 14" fill="none" stroke="${c.blueSide}" stroke-width="4"/><path d="M-17 -30v26c0 9 34 9 34 0v-26" fill="${c.blue}"/><ellipse cy="-30" rx="17" ry="6.6" fill="${c.blueTop}"/><ellipse cy="-29.4" rx="13.5" ry="4.8" fill="${c.blueSide}"/><path d="M-4 -44c-5 -6 5 -9 0 -16M6 -42c-5 -6 5 -9 0 -16" fill="none" stroke="${c.lo}" stroke-width="2" stroke-linecap="round"/></g>`;
};
export const plant = (c: Look, x: number, y: number, z = 0, s = 1) => {
  const [a, b] = at(x, y, z);
  const o = `stroke="${c.blueSide}" stroke-width=".8" stroke-linejoin="round"`;
  const leaf = (w: number, l: number, f: string) =>
    `<path transform="rotate(${w} 0 -34)" d="M0 -34C-14 ${n(-34 - l * 0.45)} -8 ${n(-34 - l * 0.85)} 0 ${-34 - l}C8 ${n(-34 - l * 0.85)} 14 ${n(-34 - l * 0.45)} 0 -34z" fill="${f}" ${o}/>`;
  return `<g transform="translate(${n(a)} ${n(b)}) scale(${s})">${leaf(-58, 46, c.blueSide)}${leaf(54, 48, c.blueSide)}${leaf(-30, 66, c.blue)}${leaf(28, 70, c.blueTop)}${leaf(-3, 84, c.blue)}<path d="M-20 -36l5 34c4 6 26 6 30 0l5 -34z" fill="url(#front)" stroke="${c.mid}"/><ellipse cy="-36" rx="20" ry="7" fill="url(#top)" stroke="${c.mid}"/></g>`;
};

/** An app: a small window that stands upright. `s` scales it. */
export const app = (
  c: Look,
  x: number,
  y: number,
  z: number,
  title: string,
  content: string,
  b0 = 126,
  h0 = 92,
  s = 1,
  b = b0 * s,
  h = h0 * s,
) =>
  box(c, x, y, z, b, 6, h, { front: c.card, side: c.blueSide, top: c.blueTop, edge: c.blue, highlight: "" }) +
  onFront(
    x,
    y + 6,
    z + h,
    `<g transform="scale(${s})">` +
      rect(0, 0, b0, 16, c.blue) +
      [0, 1, 2].map((i) => dot(8 + i * 6.4, 8, 1.9, "#ffffff", `opacity=".8"`)).join("") +
      write(title, 31, 11.4, 9, "#ffffff", "m") +
      content +
      "</g>",
  );
export const guests = (c: Look, names: string[]) =>
  names.map((t, i) => dot(15, 31 + i * 21, 6.4, i % 2 ? c.blueTop : c.faint) + write(t, 28, 34.8 + i * 21, 10.6, c.ink, "i5")).join("");

// The cloud ---------------------------------------------------------------------------------------------------------------
export type Circle = readonly [x: number, z: number, r: number];
/** The outline of overlapping circles above a straight lower edge, as points in x and z. */
export const outline = (circles: readonly Circle[], z0 = 0) => {
  const l = circles[0]!,
    r = circles.at(-1)!,
    xl = l[0] - l[2],
    xr = r[0] + r[2],
    p: Point[] = [];
  const corner = 26,
    height = (x: number) => Math.max(...circles.map(([a, z, q]) => (Math.abs(x - a) >= q ? -1e9 : z + Math.sqrt(q * q - (x - a) ** 2))));
  for (let i = 0; i <= 90; i += 10) {
    const w = (i * Math.PI) / 180;
    p.push([xl + corner - corner * Math.sin(w), z0 + corner - corner * Math.cos(w)]);
  }
  const steps = 420;
  let last: Point = [xl, l[1]];
  p.push(last);
  for (let i = 0; i <= steps; i++) {
    const x = xl + (xr - xl) * (0.5 - 0.5 * Math.cos((i / steps) * Math.PI)),
      z = i === 0 ? l[1] : i === steps ? r[1] : height(x);
    if (Math.hypot(x - last[0], z - last[1]) > 2.5) {
      last = [x, z];
      p.push(last);
    }
  }
  p.push([xr, r[1]]);
  for (let i = 90; i >= 0; i -= 10) {
    const w = (i * Math.PI) / 180;
    p.push([xr - corner + corner * Math.sin(w), z0 + corner - corner * Math.cos(w)]);
  }
  return p;
};
/** The cloud: a thick slab, lit from the inside, that stands behind the machines. */
export const cloud = (c: Look, x: number, y: number, z: number, u: readonly Point[], thick = 26, id = "") => {
  const slab = (yy: number) => u.map(([a, b]) => at(x + a, yy, z + b)),
    face = slab(y + thick);
  let stack = "";
  for (let i = 0; i < thick; i += 2)
    stack += `<use href="#w${id}" x="${n(0.2514 * (thick - i))}" y="${n(-0.481 * (thick - i))}" fill="${c.cloudSide}"/>`;
  return `<defs><path id="w${id}" d="${path(face)}"/></defs><use href="#w${id}" fill="${c.glow}" opacity="${c.glowA}" filter="url(#halo)"/><g opacity="${c.name === "light" ? 1 : 0.55}">${stack}</g><use href="#w${id}" fill="url(#cloud)" stroke="${c.cloudLine}" stroke-width="3.2" stroke-linejoin="round"/><use href="#w${id}" fill="url(#lines)"/>`;
};

// The page ----------------------------------------------------------------------------------------------------------------
export const floor = (c: Look, x: number, y: number, b: number, t: number, h = 26) => {
  const s = [at(x + 10, y + 30, -h), at(x + b, y + 30, -h), at(x + b, y + t + 34, -h), at(x + 10, y + t + 34, -h)];
  return (
    poly(s, c.shadow, "none", 0, `opacity="${c.shadowA}" filter="url(#far)"`) +
    box(c, x, y, -h, b, t, h, { front: "url(#floorfront)", top: "url(#floor)", side: "url(#side)", edge: c.lo })
  );
};
const gradient = (id: string, f: string[], across = false) =>
  `<linearGradient id="${id}" x2="${across ? 1 : 0}" y2="${across ? 0 : 1}"><stop stop-color="${f[0]}"/><stop offset="1" stop-color="${f[1]}"/></linearGradient>`;
/** What every picture needs: gradients, blurs, and a pale band that grows out of the page, starting at `band`. */
export const picture = (
  c: Look,
  W: number,
  H: number,
  band: number,
  title: string,
  content: string,
  style = "",
) => `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" role="img" aria-labelledby="t"><title id="t">${title}</title>${style && `<style>${style}</style>`}
<defs>${gradient("front", c.front)}${gradient("side", c.side)}${gradient("top", c.top)}${gradient("floor", c.floor)}${gradient("floorfront", c.floorFront)}${gradient("glass", c.glass)}${gradient("cloud", c.cloud)}${gradient("wood", c.wood)}
<linearGradient id="shine" x2="1" y2="1"><stop stop-color="#fff" stop-opacity=".16"/><stop offset=".42" stop-color="#fff" stop-opacity=".03"/><stop offset=".43" stop-color="#fff" stop-opacity="0"/></linearGradient>
<linearGradient id="grow" x2="0" y2="1"><stop stop-color="#fff" stop-opacity="0"/><stop offset=".25" stop-color="#fff" stop-opacity=".5"/><stop offset=".6" stop-color="#fff"/></linearGradient><mask id="m"><rect y="${band}" width="${W}" height="${H - band}" fill="url(#grow)"/></mask>
<pattern id="s" width="8" height="8" patternUnits="userSpaceOnUse"><rect width="1" height="8" fill="${c.stripe}"/></pattern><pattern id="lines" width="8" height="8" patternUnits="userSpaceOnUse"><rect width="1" height="8" fill="${c.name === "light" ? "rgba(21,86,240,.07)" : "rgba(190,210,255,.06)"}"/></pattern>
<radialGradient id="spot"><stop stop-color="${c.glow}" stop-opacity="${c.name === "light" ? 0.3 : 0.55}"/><stop offset="1" stop-color="${c.glow}" stop-opacity="0"/></radialGradient>
<filter id="near" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="7"/></filter><filter id="far" x="-20%" y="-40%" width="140%" height="200%"><feGaussianBlur stdDeviation="16"/></filter><filter id="halo" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="24"/></filter>
<clipPath id="round"><rect y="${band}" width="${W}" height="${H - band}" rx="16"/></clipPath></defs>
<g clip-path="url(#round)"><g mask="url(#m)"><rect y="${band}" width="${W}" height="${H - band}" fill="${c.wash}"/><rect y="${band}" width="${W}" height="${H - band}" fill="url(#s)"/></g></g>
${content}</svg>`;
/** The headline in two colours: lines from `soft` on are grey. */
export const headline = (c: Look, W: number, rows: string[], soft: number, g: number, onTop = 86) =>
  rows.map((t, i) => centered(t, W / 2, onTop + i * g * 1.1, g, i >= soft ? c.soft : c.ink, "i6", -0.035)).join("");
