// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Two requests of one object, one of them in a critical section. The path
// names the case, see critical_section_conformance.rs.
import { DurableObject, RpcStub, RpcTarget } from "cloudflare:workers";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// Calls that nobody awaits one by one. An object takes both kinds of them.
const callAll = (stub, isObject) =>
  Promise.all(Array.from({ length: 20 }, (_, index) =>
    isObject && index % 3 === 0 ? stub.fetch(`http://object/${index}`) : stub.arrive(index)));
const inOrder = (arrived) => String(arrived.join() === [...Array(20).keys()].join());

class Arrivals extends RpcTarget {
  #list = [];
  arrive(index) {
    this.#list.push(index);
  }
  list() {
    return this.#list;
  }
}

export class Facet extends DurableObject {
  #arrivals = new Arrivals();
  arrive(index) {
    this.#arrivals.arrive(index);
  }
  async fetch(request) {
    const path = new URL(request.url).pathname.slice(1);
    if (path.startsWith("again/")) return new Response(await this.again("fetch", path.slice(6)));
    if (path === "trace") this.leaveTrace("fetch");
    else this.arrive(Number(path));
    return new Response();
  }
  arrived() {
    return this.#arrivals.list();
  }
  arrivals() {
    return this.#arrivals;
  }

  // Wakes when the object was ended under it, and leaves a trace on every way.
  async wakesLate(name) {
    await new Promise((wake) => (woken[name] = wake));
    const { kv } = this.ctx.storage;
    const other = this.env.STORE.get(this.env.STORE.idFromName(`${name} trace`));
    await Promise.allSettled([
      (async () => kv.put("late", 1))(),
      (async () => kv.delete("early"))(),
      (async () => other.leaveTrace("rpc"))(),
      (async () => other.fetch("http://object/trace"))(),
      (async () => this.env.SELF.fetch(`http://self/trace/${name}`))(),
      (async () => caches.default.put(cached(name), new Response("late")))(),
    ]);
  }
  early() {
    this.ctx.storage.kv.put("early", 1);
  }
  entries() {
    return [...this.ctx.storage.kv.list()].map(([key]) => key).join();
  }
}
// The requests of `wakesLate`. An old and a new object share the isolate.
const woken = {};
const cached = (name) => `http://cache/${encodeURIComponent(name)}`;

// Ends its object, and goes on: the call that runs here belongs to another one.
class Ender extends RpcTarget {
  #ctx;
  constructor(ctx) {
    super();
    this.#ctx = ctx;
  }
  async end(name) {
    this.#ctx.abort("ended");
    const { storage } = this.#ctx;
    const calls = [storage.put("late", 1), storage.delete("early"), storage.deleteAll(), storage.setAlarm(1),
      storage.deleteAlarm(), storage.get("early"), storage.list(), storage.getAlarm(), storage.sync()];
    said[name] = (await Promise.allSettled(calls)).map(({ status }) => status === "rejected" ? "no" : "yes");
  }
}
const enders = {};
const said = {};

export class Store extends Facet {
  // Without a handler, setAlarm() refuses.
  alarm() {}

  // The stub lives as long as the event that made it.
  async offersEnder(name) {
    enders[name] = new RpcStub(new Ender(this.ctx));
    await sleep(500);
  }
  async endsOther(name) {
    await enders[name].end(name).catch(() => {});
    await sleep(50);
    return String(said[name]);
  }

  async arrivedAtFacet() {
    const facet = this.ctx.facets.get("facet", () => ({ class: this.ctx.exports.Facet }));
    await callAll(facet, true);
    return facet.arrived();
  }

  // The parent ends its facet while a request of the facet waits. `when` names
  // the turn in which that request wakes.
  async endsFacet(name, how, when) {
    const facet = () => this.ctx.facets.get("facet", () => ({ class: this.ctx.exports.Facet }));
    await facet().early();
    const waits = facet().wakesLate(name).then(() => "answered", (error) => error.message);
    await sleep(50);
    this.ctx.facets[how]("facet", new Error("ended"));
    if (when === "later") await facet().early();
    woken[name]();
    const answer = await waits;
    await sleep(100);
    return `${answer}: ${await facet().entries()}`;
  }
  leaveTrace(way) {
    this.ctx.storage.kv.put(way, 1);
  }
  wake(name) {
    woken[name]();
  }
  again(way, times) {
    return this.env.SELF.fetch(`http://self/through/${way}/${times}`).then((answer) => answer.text(), () => "-1");
  }

  // A transaction that stays open until the other request had its chance to
  // write into it, and then rolls back.
  async rolledBack() {
    await this.ctx.storage.transaction(async (transaction) => {
      await transaction.put("half", 1);
      await sleep(200);
      throw new Error("rolled back");
    }).catch(() => {});
  }

  // What `way` brings back arrives while the transaction of `rolledBack` is
  // open.
  async writesAfter(way) {
    const arrives = {
      timer: () => sleep(150),
      r2: () => this.during(() => this.env.R2.head("nothing")),
      kv: () => this.during(() => this.env.KV.get("nothing")),
      d1: () => this.during(() => this.env.D1.prepare("SELECT 1").all()),
      fetch: () => this.env.SELF.fetch("http://self/slow"),
      object: () => this.env.STORE.get(this.env.STORE.idFromName("other")).slow(),
    }[way]();
    await arrives;
    this.ctx.storage.kv.put("acknowledged", 1);
  }

  // Calls short operations, one after the other, until the transaction of the
  // other request is open.
  async during(operation) {
    for (const end = Date.now() + 150; Date.now() < end; ) await operation();
  }
  async slow() {
    await sleep(150);
  }

  // Nobody awaits these calls. What follows in the same turn must see them, in
  // the order of the calls.
  async unawaited() {
    const { storage } = this.ctx;
    const seen = [];
    const see = () => seen.push(`[${this.entries()}]`);
    storage.put("a", 1);
    see();
    storage.put({ b: 1, c: 1 });
    storage.delete("a");
    see();
    storage.deleteAll();
    storage.put("d", 1);
    see();
    storage.put("before", 1);
    try {
      storage.transactionSync(() => {
        storage.put("half", 1);
        storage.setAlarm(Date.now() + 1e9);
        throw new Error("rolled back");
      });
    } catch {}
    see();
    await sleep(0);
    see();
    return `${seen.join(" ")} ${await storage.getAlarm()}`;
  }

  // The request answers first. Its transaction begins 20 ms later.
  answersBeforeItsTransaction() {
    this.ctx.waitUntil(sleep(20).then(() => this.ctx.storage.transaction(() => sleep(20))));
  }
  abort() {
    this.ctx.abort("aborted");
  }
}

export default {
  async fetch(request, env) {
    const [, mode, way, times] = new URL(request.url).pathname.split("/");
    // A stub that has seen its object stop stays broken, so each call takes its own.
    const object = () => env.STORE.get(env.STORE.idFromName(`${mode} ${way}`));
    if (mode === "slow") {
      await sleep(150);
      return new Response("slow");
    }
    if (mode === "overlap") {
      const writes = object().writesAfter(way);
      await sleep(50);
      await Promise.all([writes, object().rolledBack()]);
      return new Response(await object().entries());
    }
    if (mode === "said") {
      await object().early();
      object().offersEnder(`${mode} ${way}`).catch(() => {});
      await sleep(50);
      const answers = await env.STORE.get(env.STORE.idFromName("ends another")).endsOther(`${mode} ${way}`);
      return new Response(`${answers}: ${await object().entries()}`);
    }
    if (mode === "unawaited") return new Response(await object().unawaited());
    if (mode === "abort") {
      const hangs = await Promise.all(Array.from({ length: 120 }, async (_, index) => {
        const store = () => env.STORE.get(env.STORE.idFromName(`abort ${index}`));
        await store().entries();
        const transaction = store().answersBeforeItsTransaction();
        // The abort comes around the moment the transaction begins.
        await sleep(15 + (index % 10));
        await Promise.allSettled([transaction, store().abort()]);
        await sleep(100);
        return Promise.race([store().entries().then(() => 0), sleep(3000).then(() => 1)]);
      }));
      return new Response(`${hangs.reduce((sum, hang) => sum + hang)} of 120 hang`);
    }
    if (mode === "order") {
      const orders = await Promise.all(Array.from({ length: 20 }, async (_, index) => {
        const store = env.STORE.get(env.STORE.idFromName(`order ${way} ${index}`));
        if (way === "facet") return inOrder(await store.arrivedAtFacet());
        if (way === "object") await callAll(store, true);
        else await callAll(await store.arrivals(), false);
        return inOrder(await store.arrived());
      }));
      return new Response(`${orders.filter((order) => order === "true").length} of 20 in order`);
    }
    if (mode === "beside") {
      const calls = Array.from({ length: 30 }, () => env.SELF.fetch("http://self/slow"));
      return new Response(String((await Promise.all(calls)).length));
    }
    // The same, with an object between each two calls.
    if (mode === "through") {
      // Without a limit this ends here, so that the test fails and does not hang.
      if (times === "0") return new Response("0");
      const stub = env.STORE.get(env.STORE.newUniqueId());
      const further = way === "rpc" ? await stub.again(way, times - 1)
        : await stub.fetch(`http://object/again/${times - 1}`).then((answer) => answer.text());
      return new Response(String(Number(further) + 1));
    }
    if (mode === "trace") {
      await env.STORE.get(env.STORE.idFromName(`${decodeURIComponent(way)} trace`)).leaveTrace("service");
      return new Response();
    }
    if (mode === "ended") {
      const name = `${mode} ${way}`;
      const [who, when] = way.split("-");
      let answer;
      if (who === "object") {
        await object().early();
        const waits = object().wakesLate(name).then(() => "answered", (error) => error.message);
        await sleep(50);
        await object().abort().catch(() => {});
        await object().early();
        await object().wake(name);
        answer = await waits;
        await sleep(100);
        answer += `: ${await object().entries()}`;
      } else answer = await object().endsFacet(name, who, when);
      const trace = await env.STORE.get(env.STORE.idFromName(`${name} trace`)).entries();
      const inCache = await caches.default.match(cached(name));
      return new Response(`${answer}, outside: [${trace}${inCache ? " cache" : ""}]`);
    }
    if (mode === "nested") {
      const further = await env.SELF.fetch("http://self/nested").then((answer) => answer.text(), () => "-1");
      return new Response(String(Number(further) + 1));
    }
    return new Response("ok");
  },
};
