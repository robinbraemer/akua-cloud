// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Each path does something that ended the whole server once. The app gets an
// error, or what it asked for, and the server answers the next request.

// Calls `f` from the far end of the stack upwards until it succeeds once, so
// that it runs out of room at every point on the way.
const atTheEnd = (f) => {
  let level = 0;
  let result;
  const down = () => {
    try {
      down();
    } catch {
      if (level++ < 3000 && !result) try { result = f(); } catch {}
      throw 0;
    }
  };
  try { down(); } catch {}
  return result;
};

const nested = (depth) => ":not(".repeat(depth) + "a" + ")".repeat(depth);
const rewrite = (selector) =>
  new HTMLRewriter().on(selector, { element(e) { e.setAttribute("seen", "1"); } })
    .transform(new Response("<b>x</b>"));
// Names a bundle spells out are made before it runs, so these are put together.
const late = ["URL_Pattern", "Buff_er", "Compression_Stream", "FixedLength_Stream", "set_Immediate"]
  .map((name) => name.replace("_", ""));

const tries = {
  // First: nothing has touched these names in this isolate yet.
  "first use on a full stack": () => late.map((name) => atTheEnd(() => typeof globalThis[name])).join(),
  "deep selector": () => rewrite(nested(2000)),
  "deep selector behind a quote": () => rewrite(`/*'*/${nested(2000)}`),
  "deep selector on a full stack": () => atTheEnd(() => rewrite(nested(50)) && "rewrote"),
  "close to the limit": () => rewrite(nested(49)).text(),
  "many side by side": () => rewrite("b" + ":not(a)".repeat(500)).text(),
  "toJSON on every object": () => {
    Object.prototype.toJSON = () => 1;
    try {
      const Pattern = globalThis[late[0]];
      return new Pattern({ pathname: "/:a" }).exec({ pathname: "/x" }).pathname.groups.a;
    } finally {
      delete Object.prototype.toJSON;
    }
  },
};

export default {
  async fetch(request) {
    const lines = [];
    for (const [name, attempt] of Object.entries(tries)) {
      let outcome;
      try { outcome = await attempt(); } catch (error) { outcome = String(error); }
      lines.push(`${name}: ${outcome}`);
    }
    return new Response(lines.join("\n"));
  },
};
