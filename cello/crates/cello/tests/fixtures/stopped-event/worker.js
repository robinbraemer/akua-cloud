// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// The host stops an event while its object has a transaction open. The path
// names how it stops, and where it stands: /cpu/sync, /memory/nested, ...
import { DurableObject } from "cloudflare:workers";
import process from "node:process";

const stop = {
  abort: (object) => object.ctx.abort("the application aborted"),
  exit: () => process.exit(1),
  cpu: () => {
    for (;;);
  },
  memory: () => {
    const list = [];
    for (;;) list.push({ entry: [list.length] });
  },
  // One call that fills the heap before it can look for a termination.
  json: () => JSON.parse("[" + "{},".repeat(7e6) + "{}]"),
};

const later = (value) => new Promise((resolve) => setTimeout(resolve, 5_000, value));

class Base extends DurableObject {
  add(value) {
    this.ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS entries (value)");
    this.ctx.storage.sql.exec("INSERT INTO entries VALUES (?)", value);
  }
  // Runs when its object stops, and would take long.
  async wait() {
    await new Promise((resolve) => setTimeout(resolve, 20_000));
  }
  async waitInTransaction() {
    await this.ctx.storage.transaction(() => this.wait());
  }
  // Stops after the event has answered.
  stopLater(how) {
    const rest = async () => {
      await new Promise((resolve) => setTimeout(resolve, 50));
      await this.ctx.storage.transaction(async () => {
        this.add("half");
        stop[how](this);
      });
    };
    this.ctx.waitUntil(rest());
  }
  entries() {
    return this.ctx.storage.sql.exec("SELECT value FROM entries").toArray().map((row) => row.value);
  }
  async stopIn(where, how) {
    const { storage } = this.ctx;
    const half = () => {
      this.add("half");
      stop[how](this);
    };
    if (where === "sync") storage.transactionSync(half);
    if (where === "async") await storage.transaction(async () => half());
    if (where === "nested") {
      await storage.transaction(async () => {
        this.add("outer half");
        await storage.transaction(async () => half());
      });
    }
  }
}

export class Facet extends Base {}

export class Store extends Base {
  facet() {
    return this.ctx.facets.get("facet", () => ({ class: this.ctx.exports.Facet }));
  }
  async stopIn(where, how) {
    if (where !== "facet") return super.stopIn(where, how);
    await this.facet().add("before");
    await this.facet().stopIn("sync", how);
  }
  async entries(where) {
    return where === "facet" ? [...super.entries(), ...(await this.facet().entries())] : super.entries();
  }
}

export default {
  async fetch(request, env, ctx) {
    const [, how, where] = new URL(request.url).pathname.split("/");
    // A stub that has seen its object stop stays broken, so each call takes its own.
    const object = () => env.STORE.get(env.STORE.idFromName(`${how} ${where}`));
    if (where === "entries") return new Response(String(await env.STORE.get(env.STORE.idFromName(`${how} worker`)).entries()));
    await object().add("before");
    if (where === "worker") {
      // No object stops here, only the Worker's own event, after its answer.
      const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
      ctx.waitUntil(wait(50).then(async () => {
        await object().add("kept");
        stop[how]();
        await object().add("after the stop");
      }));
      ctx.waitUntil(wait(300).then(() => object().add("beside the stop")));
      return new Response("answered");
    }
    if (where === "neighbor") {
      // Another object of the same isolate, which a full heap stops as well.
      const neighbor = () => env.STORE.get(env.STORE.idFromName(`neighbor of ${how}`));
      await neighbor().add("before");
      const waiting = neighbor().waitInTransaction().then(() => "ran to its end", (error) => error.message);
      await object().stopIn("sync", how).catch(() => {});
      const waited = await Promise.race([waiting, later("still waits")]);
      return new Response(`${waited} | ${await Promise.race([neighbor().entries(), later("no answer")])}`);
    }
    if (where === "beside") {
      const waiting = object().wait().then(() => "ran to its end", (error) => error.message);
      await object().stopIn("sync", how).catch(() => {});
      const waited = await Promise.race([waiting, later("still waits")]);
      return new Response(`${waited} | ${await object().entries()}`);
    }
    if (where === "later") {
      const waiting = object().wait().then(() => "ran to its end", (error) => error.message);
      await object().stopLater(how);
      const waited = await Promise.race([waiting, later("still waits")]);
      return new Response(`${waited} | ${await object().entries()}`);
    }
    const stopped = await object().stopIn(where, how).then(() => "ran to its end", (error) => error.message);
    await object().add("after");
    return new Response(`${stopped} | ${await object().entries(where)}`);
  },
};
