// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// An event opens facets while other events keep the isolate busy and its own
// timers fire. Opening a facet takes a turn in the isolate, and so does each of
// those timers, so the two queue behind each other.
import { DurableObject } from "cloudflare:workers";

export class Facet extends DurableObject {
  ping() {
    return 1;
  }
}

export class Root extends DurableObject {
  async open() {
    const timers = [];
    for (let ms = 1; ms <= 400; ms++) timers.push(scheduler.wait(ms));
    let answers = 0;
    for (let i = 0; i < 10; i++) {
      answers += await this.ctx.facets.get(`f${i}`, () => ({ class: this.ctx.exports.Facet })).ping();
    }
    await Promise.all(timers);
    return answers;
  }
  async busy() {
    for (let i = 0; i < 40; i++) {
      for (let n = 0; n < 2e7; n++); // The clock stands still within a turn.
      await scheduler.wait(0);
    }
  }
}

export default {
  async fetch(request, env) {
    // Each path names new objects, because only a facet's first call opens it.
    const { pathname } = new URL(request.url);
    const object = (name) => env.ROOT.get(env.ROOT.idFromName(pathname + name));
    const opens = Array.from({ length: 10 }, (_, i) => object(`opens-${i}`).open());
    await Promise.all([object("busy-1").busy(), object("busy-2").busy()]);
    const answers = await Promise.all(opens);
    return new Response(`facets answered ${answers.reduce((a, b) => a + b)}`);
  },
};
