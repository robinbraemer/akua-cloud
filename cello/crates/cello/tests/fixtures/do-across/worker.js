// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Each route answers what a Worker and the object it calls saw. The test asks
// the node that owns the object and the other one: both must say the same.
import { connect } from "cloudflare:sockets";
import { DurableObject } from "cloudflare:workers";

// A stream to a plan: `sizes` are its chunks, `end` is how it ends. Byte i is a
// function of i, so a reader sees a gap. `log` learns how the source ended.
const byteAt = (i) => (i * 31 + (i >> 8)) & 255;
function source({ id, sizes, end, type }, log) {
  let at = 0, next = 0;
  return new ReadableStream({
    type,
    async pull(controller) {
      if (next % 3 === 2) await scheduler.wait(1);
      if (next < sizes.length) {
        const chunk = new Uint8Array(sizes[next++]);
        for (let i = 0; i < chunk.length; i++) chunk[i] = byteAt(at++);
        return controller.enqueue(chunk);
      }
      if (end === "hang") return new Promise(() => {});
      log[id] = end;
      if (end === "error") controller.error(new Error("the source broke"));
      else controller.close();
    },
    cancel() { log[id] = "cancel"; },
  }, type ? { highWaterMark: 0 } : undefined);
}
// Read to the end, or up to `stop` bytes and leave.
async function drain(stream, { stop = Infinity, slow = 0 }) {
  const reader = stream.getReader();
  let at = 0, wrong = 0;
  try {
    while (at < stop) {
      const { done, value } = await reader.read();
      if (done) return { at, wrong, end: "close" };
      for (const byte of value) wrong += byte !== byteAt(at++);
      if (slow) await scheduler.wait(slow);
    }
    await reader.cancel();
    return { at, wrong, end: "stopped" };
  } catch {
    return { at, wrong, end: "error" };
  }
}

let port;
// Which callbacks of an object ran, kept where a reset does not reach.
let ran = {};
// A reset object was in the middle of a query. The next one can clear it all.
let cursor;
async function clears(object) {
  await object().leaveCursor();
  await object().reset().catch(() => {});
  return object().clears();
}
// What the caller of an ending object hears, and what the same stub says next.
async function ends(object, hows) {
  const said = (call) => call.then(() => "lives", (e) => [String(e), ...Object.keys(e).sort()]);
  const saw = {};
  for (const how of hows)
    for (const way of ["rpc", "fetch"]) {
      const stub = object();
      const first = way === "rpc" ? stub.end(how) : stub.fetch(`https://do.test/end/${how}`);
      saw[`${how} ${way}`] = [await said(first), await said(stub.ownName()), await said(object().ownName())];
    }
  return saw;
}
// Which object dies in its next constructor, and how. Kept like `ran`.
let dying = {};
const die = (ctx, how) => {
  if (how === "throw") throw new RangeError("throw");
  if (how === "exit") process.exit(4);
  ctx.abort(how);
  if (how === "abort, code left") for (const more of [1, 2, 3]) ran[more] = more;
};
// An object that dies in its constructor was never there. The call that made it
// hears why, and the next one makes a new object that works.
async function dies(object) {
  const saw = {};
  for (const how of ["abort", "abort, code left", "throw", "exit"]) {
    await object().dieNext(how).catch(() => {});
    const say = (call) => call.then((value) => value, String);
    saw[how] = [await say(object().works()), await say(object().works())];
  }
  return saw;
}
export class Across extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    const { [ctx.id.name]: how, ...others } = dying;
    dying = others;
    if (how) die(ctx, how);
  }
  dieNext(how) { dying[this.ctx.id.name] = how; this.ctx.abort("make a new one"); }
  async works() {
    await this.ctx.storage.put("works", "yes");
    const { works } = this.ctx.storage.sql.exec("SELECT 'sql' AS works").one();
    // And what it hands to others is its own, not that of the one before it.
    const other = this.env.OBJECT.getByName(`${this.ctx.id.name}-other`);
    return [works, await other.calls(() => this.ctx.storage.kv.get("works"))].join();
  }
  calls(back) { return back(); }
  log = {};
  kept = {};
  make(plan) { return source(plan, this.log); }
  take(stream, plan) { return drain(stream, plan); }
  // Streams that outlive the call that brought them.
  keep(stream, { id }) { this.kept[id] = stream; }
  takeKept(plan) { return drain(this.kept[plan.id], plan); }
  readOn(stream, plan) { drain(stream, plan).then((read) => { this.log[plan.id] = read; }); }
  twice() { const stream = ReadableStream.from([new Uint8Array(3)]); return [stream, stream]; }
  one(chunk) { return ReadableStream.from([chunk]); }
  sourceEnd(id) { return this.log[id] ?? null; }
  // An upgrade this object was handed and did not join yet.
  async holdSocket(name) {
    const upgrade = { headers: { Upgrade: "websocket" } };
    this.held = await this.env.OBJECT.getByName(name).fetch("https://do.test/", upgrade);
  }
  joinHeld() {
    const ws = this.held.webSocket;
    const answer = new Promise((resolve) => ws.addEventListener("message", ({ data }) => resolve(data)));
    ws.accept();
    ws.send("late");
    return within(answer);
  }
  // What a reset leaves with someone else: a port of this very object.
  async leavePort() {
    await this.below().mark("old");
    const { port1, port2 } = new MessageChannel();
    const ways = {
      storage: () => this.ctx.storage.kv.put("last", "stale"),
      facet: () => this.below(),
      facetAbort: () => this.ctx.facets.abort("below", new Error("stale")),
      facetDelete: () => this.ctx.facets.delete("below"),
      abort: () => this.ctx.abort("stale"),
    };
    port1.onmessage = () => {
      const saw = {};
      for (const [way, reach] of Object.entries(ways))
        try { saw[way] = ["reached", reach()]; }
        catch (error) { saw[way] = error.message.split(".")[0]; }
      port.saw = saw;
    };
    port = port2;
  }
  async pokePort() {
    const below = this.below();
    await below.mark("kept");
    port.postMessage("go");
    while (port.saw === undefined) await scheduler.wait(1);
    return { ...port.saw, last: this.ctx.storage.kv.get("last"), below: await below.marked().catch(String) };
  }
  // Everything an object can wait for that runs its code again later.
  async waitForAll(origin) {
    ran = {};
    const on = (way) => { ran[way] = (ran[way] ?? 0) + 1; };
    const all = async (way, stream) => { for await (const _ of stream) on(way); };
    setInterval(on, 20, "interval");
    AbortSignal.timeout(300).addEventListener("abort", () => on("signal"));
    this.ctx.waitUntil(scheduler.wait(300).then(() => on("waitUntil")));
    this.env.OBJECT.getByName(`${this.ctx.id.name}-other`).later(300).then(() => on("rpc"));
    fetch(`${origin}/ticks`).then(({ body }) => all("fetch", body)).catch(() => {});
    new EventSource(`${origin}/ticks`).onmessage = () => on("events");
    const tcp = connect(new URL(origin).host);
    tcp.closed.catch(() => {});
    tcp.writable.getWriter().write(new TextEncoder().encode("GET /ticks HTTP/1.1\r\nHost: x\r\n\r\n"));
    all("tcp", tcp.readable).catch(() => {});
    await scheduler.wait(200);
  }
  later(ms) { return scheduler.wait(ms); }
  async ranWithin(ms) {
    const before = { ...ran };
    await scheduler.wait(ms);
    return Object.keys(ran).filter((way) => ran[way] !== before[way]).sort();
  }
  leaveCursor() {
    const { sql } = this.ctx.storage;
    sql.exec("CREATE TABLE numbers (n)");
    sql.exec("INSERT INTO numbers VALUES (1), (2), (3)");
    cursor = sql.exec("SELECT n FROM numbers");
    cursor.next();
  }
  async clears() {
    const saw = {};
    const ways = {
      old: () => cursor.next(),
      drop: () => this.ctx.storage.sql.exec("DROP TABLE numbers").toArray(),
      deleteAll: () => this.ctx.storage.deleteAll(),
    };
    for (const [way, go] of Object.entries(ways))
      try { saw[way] = await go() ?? null; }
      catch (error) { saw[way] = error.message.split(".")[0]; }
    return saw;
  }
  mark(value) { this.value = value; }
  marked() { return this.value; }
  reset() { this.ctx.abort("reset"); }
  // Every way an object can end with the call that is running.
  end(how) {
    if (how === "exit") process.exit(3);
    if (how === "block") return this.ctx.blockConcurrencyWhile(() => { throw new RangeError("block"); });
    if (how === "later") return new Promise(() => setTimeout(() => this.ctx.abort("later"), 5));
    this.ctx.abort(new RangeError("größer"));
  }
  below() { return this.ctx.facets.get("below", () => ({ class: this.ctx.exports.Across })); }
  endBelow() { return ends(() => this.below(), ["abort", "later", "block"]); }
  ownName() { return this.ctx.id.name; }
  größe() { return this.ctx.id.name.length; }
  seen = [];
  node() { return this.env.CELLO_NODE ?? null; }
  // What the object saw since the last question.
  takeSeen() { return this.seen.splice(0); }
  #answer(ws, data) {
    if (data === "bye") return ws.close(4001, "object left");
    if (data === "last") return void this.seen.push("the last message");
    this.ctx.storage.kv.put("last", String(data));
    ws.send(typeof data === "string" ? `echo ${data}` : data);
  }
  async fetch(request) {
    const how = new URL(request.url).pathname.split("/end/")[1];
    if (how) return this.end(how);
    this.seen.push([...request.headers.keys()].sort());
    const { 0: client, 1: server } = new WebSocketPair();
    if (new URL(request.url).pathname === "/hibernate") this.ctx.acceptWebSocket(server);
    else {
      server.accept();
      server.addEventListener("message", ({ data }) => this.#answer(server, data));
      server.addEventListener("close", (e) => this.webSocketClose(server, e.code, e.reason, e.wasClean));
    }
    return new Response(null, { status: 101, webSocket: client, headers: { "x-object": "yes" } });
  }
  webSocketMessage(ws, data) { this.#answer(ws, data); }
  webSocketClose(ws, code, reason, clean) { this.seen.push([code, reason, clean]); ws.close(code, reason); }
}

const within = (promise, ms = 10_000) => Promise.race([promise, scheduler.wait(ms).then(() => "nothing came")]);

// A socket the Worker keeps: it talks, and one side closes.
async function kept(stub, path, closer) {
  const response = await stub.fetch(`https://do.test${path}`, { headers: { Upgrade: "websocket" } });
  const out = { status: response.status, header: response.headers.get("x-object"), got: [] };
  const ws = response.webSocket;
  if (!ws) return { ...out, body: await response.text() };
  ws.accept();
  const closed = new Promise((resolve) => ws.addEventListener("close", (e) => resolve([e.code, e.reason, e.wasClean])));
  let next;
  ws.addEventListener("message", ({ data }) => next(typeof data === "string" ? data : data.byteLength));
  const ask = (data) => within(new Promise((resolve) => { next = resolve; ws.send(data); }));
  out.got.push(await ask("one"), await ask("x".repeat(200_000)).then((s) => s.length), await ask(new Uint8Array(70_000)));
  if (closer === "object") ws.send("bye");
  else ws.close(4002, "worker left");
  out.closed = await within(closed);
  for (let i = 0; i < 100 && (out.object?.length ?? 0) < 2; i++) {
    out.object = [...(out.object ?? []), ...await stub.takeSeen()];
    if (out.object.length < 2) await scheduler.wait(50);
  }
  return out;
}

// Objects whose names no header takes as they are.
async function names(env, prefix) {
  const saw = {};
  for (const end of ["müller", "🙂", "two\nlines", "a\0b", "a%20b", "tail ", "tab\t"]) {
    const stub = env.OBJECT.getByName(prefix + end);
    const ws = (await stub.fetch("https://do.test/", { headers: { Upgrade: "websocket" } })).webSocket;
    ws.accept();
    const answer = new Promise((resolve) => ws.addEventListener("message", ({ data }) => resolve(data)));
    ws.send("hi");
    saw[end] = [(await stub.ownName()) === prefix + end, await stub.größe() - prefix.length, await within(answer)];
    ws.close();
  }
  return saw;
}
// What another party still has of an object once it was reset: both kinds of
// sockets to it, one it dialed itself to `stub`, and a port. A stub breaks with
// the object it called, so `object` makes a new one each time.
async function resetUnder(object, stub) {
  const saw = {};
  for (const path of ["/regular", "/hibernate"]) {
    const ws = (await object().fetch(`https://do.test${path}`, { headers: { Upgrade: "websocket" } })).webSocket;
    const closed = new Promise((resolve) => ws.addEventListener("close", (e) => resolve([e.code, e.reason, e.wasClean])));
    const answer = new Promise((resolve) => ws.addEventListener("message", resolve));
    ws.accept();
    ws.send(path);
    await within(answer);
    await object().reset().catch(() => {});
    saw[path] = await within(closed);
  }
  await object().holdSocket(stub.name);
  await object().joinHeld();
  await object().leavePort();
  await stub.takeSeen();
  await object().reset().catch(() => {});
  for (let i = 0; i < 100 && !saw.dialed?.length; i++) {
    saw.dialed = await stub.takeSeen();
    await scheduler.wait(50);
  }
  saw.port = await object().pokePort();
  return saw;
}
// What still calls back into an object: all of it while the object lives, and
// nothing once it was reset.
async function callbacks(object, origin) {
  await object().waitForAll(origin);
  const alive = await object().ranWithin(1_000);
  await object().waitForAll(origin);
  await object().reset().catch(() => {});
  return { alive, reset: await object().ranWithin(1_000) };
}
// Something to listen to.
function ticks() {
  const body = new ReadableStream({
    async pull(controller) {
      await scheduler.wait(20);
      controller.enqueue(new TextEncoder().encode("data: tick\n\n"));
    },
  });
  return new Response(body, { headers: { "content-type": "text/event-stream" } });
}
// What a stream may not do, whichever way it crossed and wherever it ends:
// lose a byte, repeat one, end early without an error, or leave its source
// running once the reader left. A source that hangs learns it with its next
// chunk at the earliest, so never.
async function stream(stub, plan) {
  const log = {};
  const total = plan.sizes.reduce((sum, size) => sum + size, 0);
  let read;
  if (plan.way === "result") read = await drain(await stub.make(plan), plan);
  else if (plan.way === "argument") read = await stub.take(source(plan, log), plan);
  else {
    await stub.keep(source(plan, log), plan);
    read = await stub.takeKept(plan);
  }
  const bad = [];
  if (read.wrong) bad.push("wrong bytes");
  if (read.end === "close" && (plan.end !== "close" || read.at !== total)) bad.push("ended early");
  if (read.end === "error" && plan.end !== "error") bad.push("broke off");
  if (read.end === "stopped" && read.at < plan.stop) bad.push("stopped early");
  let end;
  for (let i = 0; i < 200 && end == null && plan.end !== "hang"; i++) {
    end = plan.way === "result" ? await stub.sourceEnd(plan.id) : log[plan.id];
    if (end == null) await scheduler.wait(10);
  }
  if (plan.end !== "hang" && end !== plan.end && !(read.end === "stopped" && end === "cancel")) bad.push(`source: ${end}`);
  return bad.length ? [{ bad, read, total, plan: { ...plan, sizes: plan.sizes.length } }] : [];
}
// The same stream sent twice: the second time has nothing to send.
async function sentTwice(stub) {
  const sent = ReadableStream.from([new Uint8Array(3)]);
  return [(await stub.take(sent, {})).at, await stub.take(sent, {}).catch(String)];
}
// What a stream may carry, and that a stream someone read from is not sent.
async function streamRules(stub) {
  const text = async (stream) => {
    try { return await new Response(stream).text(); } catch (e) { return String(e); }
  };
  const give = (stream) => stub.take(stream, {}).catch(String);
  const from = (chunk) => ReadableStream.from([chunk]);
  const read = await stub.one("abc"), reader = read.getReader();
  await reader.read();
  reader.releaseLock();
  return {
    text: [await text(await stub.one("grün")), (await give(from("grün"))).at],
    number: [await text(await stub.one(1)), (await give(from(1))).end],
    partly: await give(read),
    // Twice in one call, by itself and as the body of a response.
    both: await Promise.all([from(new Uint8Array(3)), new Response(from(new Uint8Array(3)))]
      .map((sent) => stub.take(sent, { sent }).catch(String))),
    answered: await stub.twice().catch(String),
  };
}
function randomPlan(random, id) {
  const pick = (...of) => of[Math.floor(random() * of.length)];
  const sizes = Array.from({ length: Math.floor(random() * 12) }, () =>
    Math.floor(random() * pick(10, 5_000, 70_000, 300_000)) + 1);
  const total = sizes.reduce((sum, size) => sum + size, 0);
  const stop = total && random() < 0.4 ? 1 + Math.floor(random() * total) : undefined;
  return { id, sizes, stop, way: pick("result", "argument", "kept"), type: pick(undefined, "bytes"),
    end: stop ? pick("close", "error", "hang") : pick("close", "close", "error"), slow: pick(0, 0, 1, 5) };
}
async function randomStreams(stub, seed, count) {
  const random = () => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 32);
  const plans = Array.from({ length: count }, (_, i) => randomPlan(random, `${seed}-${i}`));
  const bad = [];
  const next = async () => { for (let plan; (plan = plans.pop());) bad.push(...await stream(stub, plan)); };
  await Promise.all([next(), next(), next(), next()]);
  return bad;
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname === "/ticks") return ticks();
    const stub = env.OBJECT.getByName(url.searchParams.get("name"));
    const answer = { name: url.searchParams.get("name"), caller: env.CELLO_NODE ?? null, throwerNode: await stub.node() };
    if (url.pathname === "/socket") {
      // Odd, but an upgrade may carry a body, and the object need not read it.
      const upgrade = { method: "POST", body: new Uint8Array(300_000), headers: { Upgrade: "websocket" } };
      const ws = (await stub.fetch("https://do.test/", upgrade)).webSocket;
      const heard = new Promise((resolve) => ws.addEventListener("message", ({ data }) => resolve(data)));
      ws.accept();
      ws.send("posted");
      answer.saw = { posted: await within(heard) };
      ws.close();
      await stub.takeSeen();
      for (const path of ["/regular", "/hibernate"])
        for (const closer of ["worker", "object"])
          answer.saw[`${path} closed by ${closer}`] = await kept(stub, path, closer).catch((e) => String(e));
    }
    // One last message, and the Worker is done without closing anything.
    if (url.pathname === "/leave") {
      const ws = (await stub.fetch("https://do.test/hibernate", { headers: { Upgrade: "websocket" } })).webSocket;
      ws.accept();
      ws.send("last");
    }
    // An upgrade that nobody joins: dropped, or passed on without a client.
    if (url.pathname === "/unjoined") {
      const upgrade = { headers: { Upgrade: "websocket" } };
      for (const path of ["/regular", "/hibernate"]) await stub.fetch(`https://do.test${path}`, upgrade);
    }
    const holder = env.OBJECT.getByName(`${url.searchParams.get("name")}-holder`);
    if (url.pathname === "/hold") answer.saw = await holder.holdSocket(answer.name);
    if (url.pathname === "/join") answer.saw = await holder.joinHeld();
    // The object that is reset is the one the caller's node may not own.
    if (url.pathname === "/reset") answer.saw = await resetUnder(() => env.OBJECT.getByName(answer.name), holder);
    if (url.pathname === "/callbacks") answer.saw = await callbacks(() => env.OBJECT.getByName(answer.name), url.origin);
    if (url.pathname === "/end") answer.saw = await ends(() => env.OBJECT.getByName(answer.name), ["abort", "later", "block", "exit"]);
    if (url.pathname === "/clears") answer.saw = await clears(() => env.OBJECT.getByName(answer.name));
    if (url.pathname === "/dies") answer.saw = await dies(() => env.OBJECT.getByName(answer.name));
    if (url.pathname === "/end-below") answer.saw = await stub.endBelow();
    if (url.pathname === "/names") answer.saw = await names(env, answer.name);
    const ask = (key) => url.searchParams.get(key);
    if (url.pathname === "/streams") answer.saw = await randomStreams(stub, Number(ask("seed")), Number(ask("count")));
    if (url.pathname === "/stream-twice") answer.saw = await sentTwice(stub);
    if (url.pathname === "/stream-rules") answer.saw = await streamRules(stub);
    // The Worker is done while the object still reads what it sent.
    if (url.pathname === "/stream-leave")
      await stub.readOn(source({ id: "w", sizes: [5, 70_000], end: "hang" }, {}), { id: ask("id") });
    // The object keeps a stream from the Worker, or the other way around, and
    // one of their nodes dies meanwhile.
    if (url.pathname === "/stream-wait")
      answer.saw = await drain(await stub.make({ id: "w", sizes: [5, 70_000], end: "hang" }), {});
    if (url.pathname === "/stream-give") {
      await stub.readOn(source({ id: "w", sizes: [5, 70_000], end: "hang" }, {}), { id: ask("id") });
      await scheduler.wait(60_000);
    }
    if (url.pathname === "/source-end") answer.saw = await stub.sourceEnd(ask("id"));
    if (url.pathname === "/seen") answer.saw = await stub.takeSeen();
    return Response.json(answer);
  },
};
