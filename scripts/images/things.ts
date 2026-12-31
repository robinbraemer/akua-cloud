// What stands on the machines, and scenes next to each other. Used by draw.ts and ideas.ts.
import { type Look, n, width, write, centered, at, poly, line, rect, dot, group, onFront, box, miniPc, app, floor, picture } from "./kit";
import { quiet, tint } from "./windows";

export const glow = (x: number, y: number, rx: number, ry: number) => {
  const [a, b] = at(x, y);
  return `<ellipse cx="${n(a)}" cy="${n(b)}" rx="${rx}" ry="${ry}" fill="url(#spot)"/>`;
};
export const ring = (cx: number, cy: number, r: number, z: number, from = 0, to = 360) =>
  Array.from({ length: 61 }, (_, i) => {
    const q = ((from + ((to - from) * i) / 60) * Math.PI) / 180;
    return at(cx + r * Math.cos(q), cy + r * Math.sin(q), z);
  });
/** The visible part of an upright cylinder between two heights. */
export const band = (cx: number, cy: number, r: number, from: number, to: number, fill: string, stroke = "none") =>
  poly([...ring(cx, cy, r, to, -12, 168), ...ring(cx, cy, r, from, 168, -12)], fill, stroke);
export const wire = (c: Look, points: readonly (readonly [number, number])[], more = "") =>
  line(
    points.map(([x, y]) => at(x, y)),
    more ? c.lo : c.blue,
    3.2,
    more,
  );

export const more = (c: Look) =>
  `<defs><linearGradient id="tin"><stop stop-color="${c.front[1]}"/><stop offset=".25" stop-color="${c.name === "light" ? "#ffffff" : "#7d8596"}"/><stop offset="1" stop-color="${c.side[1]}"/></linearGradient><linearGradient id="label"><stop stop-color="${c.blueSide}"/><stop offset=".3" stop-color="${c.blueTop}"/><stop offset=".55" stop-color="${c.blue}"/><stop offset="1" stop-color="${c.blueSide}"/></linearGradient><radialGradient id="well"><stop stop-color="#ffffff" stop-opacity=".9"/><stop offset="1" stop-color="${c.blueTop}" stop-opacity=".25"/></radialGradient><linearGradient id="plan" x2="0" y2="1"><stop stop-color="${c.name === "light" ? "#ffffff" : "#24315c"}"/><stop offset="1" stop-color="${c.name === "light" ? "#e3ebff" : "#1a2446"}"/></linearGradient></defs>`;
export const planned = (c: Look) => ({ front: "url(#plan)", side: "url(#plan)", top: "url(#plan)", edge: c.blue, highlight: "" });
export const dashed = (content: string) => `<g stroke-dasharray="5 4.5">${content}</g>`;
export const database = (c: Look, cx: number, cy: number, r: number, h: number, z = 0) => {
  let out = z ? "" : poly(ring(cx + 4, cy + 26, r, 0), c.shadow, "none", 0, `opacity="${c.shadowA}" filter="url(#near)"`);
  for (let i = 0; i < 3; i++) {
    const to = z + ((i + 1) * h) / 3;
    out +=
      band(cx, cy, r, z + (i * h) / 3 + 3, to, "url(#label)", c.blueSide) +
      poly(ring(cx, cy, r, to), i === 2 ? c.blueTop : c.blueSide, c.blueSide);
  }
  return out;
};
export const network = (c: Look, x: number, y: number) => {
  const p = [at(x + 14, y + 30, 26), at(x + 60, y + 30, 96), at(x + 104, y + 30, 34), at(x + 60, y + 30, 40)] as const;
  return (
    line([p[0], p[1], p[2], p[0]], c.blue, 1.8) +
    [p[0], p[1], p[2]].map((q) => line([q, p[3]], c.blue, 1.8)).join("") +
    p
      .map(
        ([a, b], i) =>
          `<circle cx="${n(a)}" cy="${n(b)}" r="${i === 3 ? 11 : 14}" fill="${tint(c)}" stroke="${c.blue}" stroke-width="1.8"/>`,
      )
      .join("")
  );
};
export const doorway = "M14 132V44a25 25 0 0 1 50 0V132";
export const door = (c: Look, x: number, y: number) =>
  dashed(
    box(c, x, y, 0, 78, 22, 132, planned(c)) +
      onFront(x, y + 22, 132, `<path d="${doorway}" fill="${c.card}" fill-opacity=".7" stroke="${c.blue}" stroke-width="1.6"/>`),
  ) + onFront(x, y + 22, 132, dot(55, 88, 3.4, c.blue));
export const containers = (c: Look, x: number, y: number) => {
  const one = (a: number, z: number) =>
    box(c, x + a, y, z, 62, 58, 40, planned(c)) +
    onFront(x + a, y + 58, z + 40, [0, 1, 2, 3, 4].map((i) => rect(8 + i * 11, 7, 1.4, 26, c.blue, 0, 'opacity=".6"')).join(""));
  return dashed(one(0, 0) + one(66, 0) + one(32, 41));
};
export const cubes = (c: Look, x: number, y: number) =>
  [0, 1, 2]
    .flatMap((z) =>
      [0, 1].flatMap((d) =>
        [0, 1, 2].filter((a) => z < 2 || (a < 2 && d > 0)).map((a) => box(c, x + a * 37, y + d * 37, z * 36, 32, 32, 32, planned(c))),
      ),
    )
    .join("");

// Step by step: a few scenes next to each other, or below each other on a narrow page -------------------------------------

export type Scene = { draw: (c: Look) => string; title: string; text: readonly string[] };
export const steps = (title: string, scenes: readonly Scene[]) => {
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
export const L = 14;
export const M = 78;
export const S = 142; // where a machine stands in a scene: left, middle, right
export const pc = (c: Look, x: number, on = true) => miniPc(c, x, 24, 0, on);
export const page = (c: Look, x: number, name = "shop", tone = c.blue) =>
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
export const gap = (c: Look, x: number, z = 26) =>
  dashed(onFront(x + 1, 58, z + 71, rect(0, 0, 91, 71, "none", 2, `stroke="${c.blue}" stroke-width="1.8"`)));

/** Two private networks across the same two machines. Each has its own colour. */
export const twoNetworks = (c: Look) => {
  const net = (y: number, up: number, colour: string, name: string) => {
    const [a, b] = [at(L + 46, y, 26), at(S + 46, y, 26)] as const,
      x = (a[0] + b[0]) / 2,
      top = (a[1] + b[1]) / 2 - up,
      text = width(name, 13, "i6");
    return (
      `<path d="M${n(a[0])} ${n(a[1])}Q${n(x)} ${n(top - up)} ${n(b[0])} ${n(b[1])}" fill="none" stroke="${colour}" stroke-width="3.4"/>` +
      dot(a[0], a[1], 6, colour) +
      dot(b[0], b[1], 6, colour) +
      rect(x - text / 2 - 9, top - 10.5, text + 18, 21, c.card, 10, `stroke="${colour}" stroke-width="1.6"`) +
      write(name, x - text / 2, top + 4.5, 13, colour, "i6")
    );
  };
  return pc(c, L) + pc(c, S) + net(40, 74, c.blue, "shop") + net(84, 38, c.name === "light" ? "#0b8f5a" : "#3ddc97", "office");
};
