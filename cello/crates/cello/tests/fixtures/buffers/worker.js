// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// What an app hands over as bytes arrives, whatever holds it, or the call fails.
import { DurableObject } from "cloudflare:workers";
import { randomFillSync } from "node:crypto";

const views = {
  plain: () => new Uint8Array(new ArrayBuffer(32)),
  resizable: () => new Uint8Array(new ArrayBuffer(32, { maxByteLength: 64 })),
  "resizable part": () => new Uint8Array(new ArrayBuffer(64, { maxByteLength: 128 }), 16, 32),
  shared: () => new Uint8Array(new SharedArrayBuffer(32)),
  growable: () => new Uint8Array(new SharedArrayBuffer(32, { maxByteLength: 64 })),
  memory: () => new Uint8Array(new WebAssembly.Memory({ initial: 1 }).buffer, 64, 32),
};

const buffers = {
  plain: () => new ArrayBuffer(32),
  empty: () => new ArrayBuffer(0),
  resizable: () => new ArrayBuffer(32, { maxByteLength: 64 }),
  "resizable empty": () => new ArrayBuffer(0, { maxByteLength: 64 }),
  grown: () => {
    const buffer = new ArrayBuffer(8, { maxByteLength: 64 });
    buffer.resize(32);
    return buffer;
  },
  shared: () => new SharedArrayBuffer(32),
  "shared growable": () => new SharedArrayBuffer(32, { maxByteLength: 64 }),
  shrunk: () => {
    const buffer = new ArrayBuffer(64, { maxByteLength: 64 });
    buffer.resize(32);
    return buffer;
  },
};

export class Store extends DurableObject {
  // The names of the buffers whose bytes SQLite did not get as they were.
  bind() {
    const { sql } = this.ctx.storage;
    return Object.entries(buffers).filter(([, make]) => {
      const buffer = make();
      const bytes = new Uint8Array(buffer).map((_, i) => i + 1);
      new Uint8Array(buffer).set(bytes);
      // Beside an object the binds take another way to SQLite.
      return [1, { beside: 1 }].some((other) => {
        const { kind, hex } = sql.exec("SELECT typeof(?2) AS kind, hex(?2) AS hex, ?1", other, buffer).one();
        return kind !== "blob" || hex !== bytes.toHex().toUpperCase();
      });
    }).map(([name]) => name);
  }
}

export default {
  async fetch(request, env) {
    const wrong = [];
    let cases = 0;
    const check = (name, right) => {
      cases++;
      if (!right) wrong.push(name);
    };
    for (const [kind, view] of Object.entries(views))
      for (const fill of [(bytes) => crypto.getRandomValues(bytes), randomFillSync])
        check(`random ${kind}`, fill(view()).some((byte) => byte !== 0));
    const lost = await env.STORE.getByName("a").bind();
    for (const name of Object.keys(buffers)) check(`sql ${name}`, !lost.includes(name));
    return new Response(`${cases} cases, ${wrong.length} wrong\n${wrong.join("\n")}`.trim());
  },
};
