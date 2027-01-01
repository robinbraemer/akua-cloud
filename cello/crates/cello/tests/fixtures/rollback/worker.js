// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// A transaction that fails leaves the storage as it was, whatever it called.
import { DurableObject } from "cloudflare:workers";

// In the year 2096. The clock stands at zero while the module loads.
const time = 4e12;
const reads = null;

// What each method of the storage does here. The names come from the objects
// themselves, so a method that is missing below fails the test.
const methods = {
  storage: {
    put: [(storage) => storage.put("new", 1), (storage) => storage.put({ new: 1, old: 2 })],
    delete: [(storage) => storage.delete("old"), (storage) => storage.delete(["old"])],
    deleteAll: [(storage) => storage.deleteAll()],
    setAlarm: [(storage) => storage.setAlarm(time + 5)],
    deleteAlarm: [(storage) => storage.deleteAlarm()],
    get: reads,
    getAlarm: reads,
    getBookmarkForTime: reads,
    getCurrentBookmark: reads,
    list: reads,
    onNextSessionRestoreBookmark: reads,
    sync: reads,
    transaction: reads,
    transactionSync: reads,
  },
  kv: {
    put: [({ kv }) => kv.put("new", 1)],
    delete: [({ kv }) => kv.delete("old")],
    get: reads,
    list: reads,
  },
  sql: {
    exec: [
      ({ sql }) => sql.exec("UPDATE entries SET value = 2").toArray(),
      ({ sql }) => sql.exec("DROP TABLE entries"),
    ],
    Cursor: reads,
    Statement: reads,
  },
};

const namesOf = (object) => {
  const names = new Set();
  for (let level = object; level !== Object.prototype; level = Object.getPrototypeOf(level))
    for (const [name, { value }] of Object.entries(Object.getOwnPropertyDescriptors(level)))
      if (typeof value === "function" && name !== "constructor") names.add(name);
  return names;
};

class Failure extends Error {}
const fail = () => {
  throw new Failure();
};
const caught = (error) => {
  if (!(error instanceof Failure)) throw error;
};
// What `check` hears about a refused call is enough.
const quietly = (call) => void call?.catch?.(() => {});
const settled = (call) => Promise.allSettled([call]);

// Each of them ends without what `change` did.
const undone = {
  sync: (storage, change) => {
    try {
      storage.transactionSync(() => {
        quietly(change(storage));
        fail();
      });
    } catch (error) {
      caught(error);
    }
  },
  async: (storage, change) =>
    storage.transaction(async () => {
      quietly(change(storage));
      fail();
    }).catch(caught),
  awaited: (storage, change) =>
    storage.transaction(async () => {
      await settled(change(storage));
      fail();
    }).catch(caught),
};
// Only the storage's own methods exist on the object a transaction hands out.
const undoneByTransaction = {
  handed: (storage, change) =>
    storage.transaction(async (transaction) => {
      await settled(change(transaction));
      fail();
    }).catch(caught),
};
// The inner one fails, and the outer one goes on and commits.
const within = {
  "within sync": (inner) => (storage, change) =>
    storage.transactionSync(() => {
      storage.kv.put("outer", 1);
      inner(storage, change);
      storage.kv.put("outer", 2);
    }),
  "within async": (inner) => (storage, change) =>
    storage.transaction(async () => {
      storage.kv.put("outer", 1);
      await inner(storage, change);
      storage.kv.put("outer", 2);
    }),
};
// The calls do change something, or the cases above would prove nothing.
const kept = {
  sync: (storage, change) => storage.transactionSync(() => quietly(change(storage))),
  async: (storage, change) => storage.transaction(async () => void (await settled(change(storage)))),
};

const forms = { ...undone, ...undoneByTransaction };
for (const [name, nest] of Object.entries(within))
  for (const [inner, form] of Object.entries(name === "within sync" ? { sync: undone.sync } : undone))
    forms[`${inner} ${name}`] = nest(form);

export class Store extends DurableObject {
  // Without a handler, setAlarm() refuses.
  alarm() {}

  async state() {
    const { storage } = this.ctx;
    const table = storage.sql.exec("SELECT 1 FROM sqlite_master WHERE name = 'entries'").toArray();
    return JSON.stringify([
      [...storage.kv.list()],
      table.length > 0 && storage.sql.exec("SELECT value FROM entries").toArray(),
      await storage.getAlarm(),
    ]);
  }

  async missing() {
    const { storage } = this.ctx;
    const missing = (object, listed) => [...namesOf(object)].filter((name) => !(name in listed));
    return [
      ...missing(storage, methods.storage),
      ...missing(storage.kv, methods.kv),
      ...missing(storage.sql, methods.sql),
      ...(await storage.transaction(async (transaction) => missing(transaction, methods.storage))),
    ];
  }

  // Runs one call in one form, and says what is wrong.
  async check(mustStay, form, of, method, index) {
    const { storage } = this.ctx;
    let refused = "";
    const change = (target) => {
      const call = methods[of][method][index](target);
      call?.catch?.((error) => (refused = error.message));
      return call;
    };
    storage.sql.exec("CREATE TABLE entries (value)");
    storage.sql.exec("INSERT INTO entries VALUES (1)");
    storage.kv.put("old", 1);
    await storage.setAlarm(time);
    // What goes on after the failure commits this.
    const goesOn = /within/.test(form);
    if (goesOn) storage.kv.put("outer", 2);
    const before = await this.state();
    if (goesOn) storage.kv.delete("outer");
    try {
      await (mustStay ? kept : forms)[form](storage, change);
    } catch (error) {
      refused = error.message;
    }
    // A call that waits before it writes does so now.
    await new Promise((resolve) => setTimeout(resolve));
    const after = await this.state();
    const name = `${of}.${method} ${index}, ${mustStay ? "kept" : "undone"} ${form}`;
    // workerd deletes everything inside `transactionSync` and cannot take it
    // back. Cello refuses, as both do inside `transaction`.
    const mayRefuse = method === "deleteAll";
    if (refused && !mayRefuse) return [`${name}: ${refused}`];
    return (after === before) === (mustStay && !refused) ? [`${name}: ${after}`] : [];
  }
}

export default {
  async fetch(request, env) {
    const object = () => env.STORE.get(env.STORE.newUniqueId());
    const wrong = (await object().missing()).map((name) => `${name} is not in the list`);
    let checked = 0;
    for (const [of, calls] of Object.entries(methods))
      for (const [method, changes] of Object.entries(calls))
        for (const index of (changes ?? []).keys()) {
          const cases = [
            ...Object.keys(kept).map((form) => [true, form]),
            ...Object.keys(forms)
              .filter((form) => of === "storage" || !(form in undoneByTransaction))
              .map((form) => [false, form]),
          ];
          const found = await Promise.all(
            cases.map((how) => object().check(...how, of, method, index)),
          );
          wrong.push(...found.flat());
          checked += cases.length;
        }
    return new Response([...wrong, `${checked} cases, ${wrong.length} wrong`].join("\n"));
  },
};
