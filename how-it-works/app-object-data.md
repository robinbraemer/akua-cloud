# App, object, data

An app is code that answers. An object is one thing it remembers. The data is a small database that only this object opens.

Three words explain most of akua. If you know Cloudflare, you know them already: a Worker, a Durable Object, and its storage. It is the same code.

> Picture: Three steps. The app shop runs on both machines and keeps nothing. The object table 7 is open on one of them only. Its data lies there and as a copy on the other one.

| | App | Object |
| --- | --- | --- |
| **Where does it run?** | On every machine | On one machine at a time |
| **How many are there?** | One for each folder you deploy | As many as you have things: one for each table, shop, document |
| **What does it remember?** | Nothing you can rely on | Everything it has stored |
| **Its machine dies** | The app is on the others too | Another machine opens it, with its data |

## In code

A restaurant. Each table is an object, and the app only finds the right one:

```js title="index.js"
import { DurableObject } from "cloudflare:workers";

export class Table extends DurableObject {
  order(dish) {
    const orders = this.ctx.storage.kv.get("orders") ?? [];
    orders.push(dish);
    this.ctx.storage.kv.put("orders", orders);
    return orders;
  }
}

export default {
  // POST /7/soup
  async fetch(request, env) {
    const [, table, dish] = new URL(request.url).pathname.split("/");
    return Response.json(await env.TABLES.getByName(table).order(dish));
  },
};
```

Nobody created table 7 before. It exists as soon as somebody orders there.

## One order, step by step

1. **The app asks for table 7.** The runtime looks up which machine has it. If none has, one opens it and this is written down, so that no other machine opens it as well.
2. **The call goes to that machine.** If the table was asleep, it wakes up: its class starts anew and its database is opened.
3. **`order()` runs.** Calls come one after another. Only while one waits for something outside, a `fetch()` for example, another may slip in between.
4. **The soup is written** into the database, on the disk of the same machine.
5. **The answer is held back** until a second machine has the soup on its disk too, or the storage outside has it. On a single Mac, its own disk is enough.
6. **The answer leaves.**

You write none of this. There is no `await` for it in the code above.

## If it goes wrong right there

| When | What happened to the soup |
| --- | --- |
| Before step 4 | It was never written, and nobody was told that it was |
| Between 4 and 5, the machine dies | It was on one disk only. Nobody got a yes, so nobody relies on it |
| Between 5 and 6 | It counts, but the guest did not hear about it. [What your app can do](https://robinbraemer.github.io/akua-cloud/how-it-works/failure.md#the-answer-got-lost) |
| After 6 | It counts. The next machine opens the table with the soup on it |
| Nobody can take the copy | The guest waits, and gets an error in the end. Never a yes that is not true |

## Why the data lives next to the code

- **Reading is not a journey.** The database is a file on the same machine. A query is a function call, not a trip through the network.
- **You rarely need locks.** Only one object opens this database, and it works in order.
- **There is nothing to connect.** No address, no password, no pool of connections.
- **It moves as one.** Wherever the object goes, its data goes too.

## What it costs

**One object is one machine's work.** A thousand tables spread over your machines. One object called `restaurant` for all of them does not, and everybody waits in the same queue. So give each thing an object of its own.

A D1 database, a KV namespace and a queue are built the same way: behind each is one object. That is comfortable for a small team, and the first thing to split when it gets busy.

**What is only in a variable is gone** when the object falls asleep, moves, or gets new code. Store what counts. [When objects sleep](https://robinbraemer.github.io/akua-cloud/how-it-works.md#what-goes-by-itself)
