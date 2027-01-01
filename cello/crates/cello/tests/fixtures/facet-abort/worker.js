// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// The parent aborts a facet `steps` steps after it called it, while the call is
// on its way to open the facet. The aborted call may neither write nor answer,
// and the facet keeps what it had and opens again.
import { DurableObject } from "cloudflare:workers";

export class Facet extends DurableObject {
  write(key) {
    this.ctx.storage.kv.put(key, 1);
    return this.keys();
  }
  keys() {
    return [...this.ctx.storage.kv.list()].map(([key]) => key).join();
  }
}

// Runs in an isolate of its own, where the parent cannot roll it back.
const LOADED = `import { DurableObject } from "cloudflare:workers";
export class Loaded extends DurableObject {
  async writeTwo(key) {
    await this.ctx.storage.transaction(async () => {
      this.ctx.storage.kv.put(key + 1, 1);
      await scheduler.wait(50);
      this.ctx.storage.kv.put(key + 2, 1);
    });
    return this.keys();
  }
  keys() {
    return [...this.ctx.storage.kv.list()].map(([key]) => key).join();
  }
}`;

export class Root extends DurableObject {
  loaded() {
    const code = () => ({
      compatibilityDate: "2026-01-01",
      mainModule: "loaded.js",
      modules: { "loaded.js": LOADED },
    });
    return this.ctx.facets.get("loaded", () => ({
      class: this.env.LOADER.get("loaded", code).getDurableObjectClass("Loaded"),
    }));
  }
  // Aborts the facet inside its transaction. The root itself goes on.
  async runLoaded(wait) {
    await this.loaded().keys();
    const aborted = this.loaded().writeTwo("aborted").catch((error) => error.message);
    await scheduler.wait(wait);
    this.ctx.facets.abort("loaded", new Error("ended"));
    const next = await this.loaded().writeTwo("next");
    return `${await aborted} ${next}`;
  }
  facet() {
    return this.ctx.facets.get("facet", () => ({ class: this.ctx.exports.Facet }));
  }
  abort() {
    this.ctx.facets.abort("facet", new Error("ended"));
  }
  // Its next instance knows nothing of an earlier run to wait for.
  async prepare() {
    await this.facet().write("first");
    await this.ctx.storage.sync();
    this.ctx.abort("prepared");
  }
  async run(steps) {
    const seen = [];
    const aborted = this.facet().write("aborted").catch((error) => error.message);
    for (let i = 0; i < steps; i++) await null;
    this.abort();
    const next = this.facet().keys();
    seen.push(await aborted, await next);
    // Opening it once more moves the rows of both runs to one name.
    seen.push(await this.facet().write("first"));
    this.abort();
    seen.push(await this.facet().keys());
    return seen.join(" ");
  }
}

export default {
  async fetch(request, env) {
    if (new URL(request.url).pathname === "/loaded") {
      const answers = await Promise.all(Array.from({ length: 48 }, (_, i) =>
        env.ROOT.getByName(`loaded ${i}`).runLoaded(i % 8).catch((error) => error.message)));
      const wrong = answers.filter((answer) => answer !== "ended next1,next2");
      return new Response(`${wrong.length} of 48 wrong ${wrong[0] ?? ""}`);
    }
    const steps = Array.from({ length: 48 }, (_, i) => i % 24);
    const answers = await Promise.all(steps.map(async (n, i) => {
      const prepared = await env.ROOT.getByName(`${i}`).prepare().catch((error) => error.message);
      const ran = await env.ROOT.getByName(`${i}`).run(n).catch((error) => error.message);
      return `${prepared} ${ran}`;
    }));
    const wrong = answers.map((answer, i) => [answer, steps[i]])
      .filter(([answer]) => answer !== "prepared ended first first first");
    const [answer, n] = wrong[0] ?? [];
    return new Response(`${wrong.length} of ${steps.length} wrong` +
      (wrong.length ? `, after ${n} steps: ${answer}` : ""));
  },
};
