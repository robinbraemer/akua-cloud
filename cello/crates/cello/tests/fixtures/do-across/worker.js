// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Each route answers what a Worker and the object it calls saw. The test asks
// the node that owns the object and the other one: both must say the same.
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
export class Across extends DurableObject {
  log = {};
  kept = {};
  make(plan) { return source(plan, this.log); }
  take(stream, plan) { return drain(stream, plan); }
  // Streams that outlive the call that brought them.
  keep(stream, { id }) { this.kept[id] = stream; }
  takeKept(plan) { return drain(this.kept[plan.id], plan); }
  readOn(stream, plan) { drain(stream, plan).then((read) => { this.log[plan.id] = read; }); }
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
  leavePort() {
    const { port1, port2 } = new MessageChannel();
    port1.onmessage = () => {
      try { port.saw = ["wrote", this.ctx.storage.kv.put("last", "stale")]; }
      catch (error) { port.saw = error.message.split(".")[0]; }
    };
    port = port2;
  }
  async pokePort() {
    port.postMessage("go");
    while (port.saw === undefined) await scheduler.wait(1);
    return [port.saw, this.ctx.storage.kv.get("last")];
  }
  reset() { this.ctx.abort("reset"); }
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
    const stub = env.OBJECT.getByName(url.searchParams.get("name"));
    const answer = { name: url.searchParams.get("name"), caller: env.CELLO_NODE ?? null, throwerNode: await stub.node() };
    if (url.pathname === "/socket") {
      answer.saw = {};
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
    if (url.pathname === "/names") answer.saw = await names(env, answer.name);
    const ask = (key) => url.searchParams.get(key);
    if (url.pathname === "/streams") answer.saw = await randomStreams(stub, Number(ask("seed")), Number(ask("count")));
    if (url.pathname === "/stream-twice") answer.saw = await sentTwice(stub);
    // The Worker is done while the object still reads what it sent.
    if (url.pathname === "/stream-leave")
      await stub.readOn(source({ id: "w", sizes: [5, 70_000], end: "hang" }, {}), { id: ask("id") });
    if (url.pathname === "/source-end") answer.saw = await stub.sourceEnd(ask("id"));
    if (url.pathname === "/seen") answer.saw = await stub.takeSeen();
    return Response.json(answer);
  },
};
