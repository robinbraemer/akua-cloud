# Remember things

Give every list, customer or game an object with a database of its own. Thirty lines, and it survives a restart.

You want an app that keeps something. Here it is a shopping list, and everybody has their own.

First ask: **what is the one thing?** Here it is a list. In a shop it would be a customer or an order, in a game one round. Each of them gets an [object](https://robinbraemer.github.io/akua-cloud/how-it-works/app-object-data.md), and each object has a database that nobody else can touch.

> Picture: One thing, one object. Three shops, each with a program and a database of its own. Two of them sleep, because nobody needs them now. When a machine dies, its objects go on at another one.

## The app

```js title="list/index.js"
import { DurableObject } from "cloudflare:workers";

const steps = [
  "CREATE TABLE item (id INTEGER PRIMARY KEY, name TEXT)",
];

export class List extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    ctx.storage.transactionSync(() => {
      const done = ctx.storage.kv.get("steps") ?? 0;
      for (const step of steps.slice(done)) ctx.storage.sql.exec(step);
      if (steps.length > done) ctx.storage.kv.put("steps", steps.length);
    });
  }
  add(name) {
    this.ctx.storage.sql.exec("INSERT INTO item (name) VALUES (?)", name);
  }
  items() {
    return this.ctx.storage.sql.exec("SELECT * FROM item ORDER BY id").toArray();
  }
}

export default {
  async fetch(request, env) {
    const list = env.LIST.getByName(new URL(request.url).pathname);
    if (request.method === "POST") await list.add(await request.text());
    return Response.json(await list.items());
  },
};
```

```jsonc title="list/wrangler.jsonc"
{
  "name": "list",
  "main": "index.js",
  "compatibility_date": "2026-01-01",
  "durable_objects": { "bindings": [{ "name": "LIST", "class_name": "List" }] },
  "migrations": [{ "tag": "v1", "new_sqlite_classes": ["List"] }]
}
```

`getByName` is the whole trick. The same name always leads to the same object, and a new name makes a new one. You do not create anything first.

## Try it

```console
$ akua deploy list
$ akua open list
```

Leave the second one running, and use another window:

```console
$ curl -d milk http://list.localhost:4400/ana
[{"id":1,"name":"milk"}]
$ curl -d bread http://list.localhost:4400/ana
[{"id":1,"name":"milk"},{"id":2,"name":"bread"}]
$ curl http://list.localhost:4400/ben
[]
```

Ana's list and Ben's are two objects. Now stop everything with `akua down`, start it with `akua up`, and ask again. Milk and bread are still there.

## Add a column later

Your lists are full, and now you want to tick things off. Add a second step. Never change an old one:

```js title="list/index.js"
const steps = [
  "CREATE TABLE item (id INTEGER PRIMARY KEY, name TEXT)",
  "ALTER TABLE item ADD COLUMN done INTEGER DEFAULT 0",
];
```

After `akua deploy list`, every list changes itself the next time somebody opens it. A list that nobody opens for a year waits a year for its new column. There is no big moment at which all databases change at once, and so none that can fail for everybody.

**The old code has to get along with the new table.** If you go back to it, the column stays. So add things, and remove a column only when no old code needs it any more.

## What to know

- **A variable is not memory.** What you keep in `this.something` is gone when the object sleeps, after about two minutes without work. Only what is in `ctx.storage` stays.
- **"Saved" is really saved.** Nobody gets an answer before the data [is safe](https://robinbraemer.github.io/akua-cloud/decisions/two-have-it.md).
- **One object does one thing at a time.** That is good for one list. One single object for all your customers would be a queue at one counter.
- **You cannot ask all objects at once.** "How many lists have milk on them?" needs a place where that is counted, or a database for all.

## Object, database, file?

| You have | Take |
| --- | --- |
| Things that each stand for themselves: a customer, a document, a game | An object, as above |
| Questions across everything: all orders of last month | [D1](https://developers.cloudflare.com/d1/), one SQLite database for the whole app |
| Small notes that are read often: settings, a session | [KV](https://developers.cloudflare.com/kv/) |
| Pictures, PDFs, backups | [R2](https://developers.cloudflare.com/r2/) |

All four are there without setting anything up. [What works, and what does not yet](https://robinbraemer.github.io/akua-cloud/reference/workers.md#bindings)
