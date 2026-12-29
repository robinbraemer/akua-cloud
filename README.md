<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/hero-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/hero-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-dark.svg">
  <img width="100%" src="docs/images/hero.svg" alt="akua. Any machine becomes the cloud. Everything else is a script. A city whose roofs form a cloud stands on a row of identical stones. One stone has dropped out, and nothing has fallen over.">
</picture>
</p>

**Put one small program on your machines, and they become one cloud. Yours.**

No machine is special. Each runs the same program and can do the same work, so any of them may fail while the others carry on. With two, a write counts only once both have it.

Nothing runs just to be there. Code starts when a request, a message or a timer needs it.

The base does as little as it can: connect machines, run code, keep data. **Everything else is a script** you can write, deploy and replace. Your app is one. A database, a private network, the front door or a whole Kubernetes cluster can be one too.

It is the programming model of Cloudflare Workers, so the same project runs there and here.

*Early days, not for production. Apps run, and a machine may fail. Much of what goes on top is still ahead: [where it stands](#where-it-stands).*

## Try it

```sh
akua up          # this machine is a cloud now. No account, no questions
cd my-worker     # any folder with a wrangler.jsonc
akua deploy      # online
akua open        # in your browser, and for nobody else
```

There is no download yet, so build it first. For now this needs a Mac with [Rust](https://rustup.rs) and the Xcode command line tools. The first build takes a while, a JavaScript engine is part of it.

```sh
git clone git@github.com:robinbraemer/akua-cloud.git && cd akua-cloud
sh scripts/build.sh
export PATH="$PWD/akua/target/release:$PATH"
```

No Worker at hand? Take `examples/guestbook`. [Getting started](docs/getting-started.md) goes on from there: your own TypeScript project, then a second machine.

## Take a machine away

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/failure-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/failure-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/failure-dark.svg">
  <img width="100%" src="docs/images/failure.svg" alt="Every write is on two machines before it counts. One machine drops out and requests wait. About six seconds later the other machine carries on, with everything that counted.">
</picture>
</p>

We did exactly this, again and again, while orders came in without a pause. In one of these runs, 4,563 orders were confirmed. **None was missing, and the longest pause was 6.2 seconds.** The machines were three virtual ones on a single computer, not servers in a data center. [All measurements](docs/status.md#measurements) say how they were made and what they do not prove.

Afterwards there is nothing to repair. Switch the machine on again and it joins by itself, or invite another one:

```sh
akua invite      # prints one command for the new machine
```

## What you can build on it

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/on-top-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/on-top-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/on-top-dark.svg">
  <img width="100%" src="docs/images/on-top.svg" alt="Six buildings on the same row of identical stones: your app, a database, a private network, a front door, containers, Kubernetes.">
</picture>
</p>

Clouds usually come with a list of services. Here you write them. This is a database service, complete:

```js
import { DurableObject, WorkerEntrypoint } from "cloudflare:workers";

// One object is one SQLite database. It wakes up for a query and moves if its machine is gone.
export class Database extends DurableObject {
  query(sql, ...values) {
    return this.ctx.storage.sql.exec(sql, ...values).toArray();
  }
}

// What other apps get to see: one function.
export class Databases extends WorkerEntrypoint {
  query(name, sql, ...values) {
    return this.env.DATABASE.get(this.env.DATABASE.idFromName(name)).query(sql, ...values);
  }
}
```

Deploy it like any app. From then on every other app in your cloud can have as many databases as it likes, each one a name:

```js
await env.DB.query("orders", "INSERT INTO orders (item) VALUES (?)", "one cloud");
```

No server was set up for this, and there is none to look after. Both halves are in [`examples/database`](examples/database) and [`examples/orders`](examples/orders), ready to deploy.

The same idea goes further down, and that is where this is heading. A script that may also act on the machines can start a program there, join machines to a private network, run containers behind their own wall, or bring up a Kubernetes cluster for software that wants one. The script decides, Linux does the work, and the next app simply uses it. That is why the base knows nothing about any of this: **what you do not like, you replace.**

## How the base works

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/inside-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/inside-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/inside-dark.svg">
  <img width="100%" src="docs/images/inside.svg" alt="Every machine is the same inside: cello runs your code, akua connects, guards and starts it, the disk keeps the data, copied. Everything else stands on top as scripts.">
</picture>
</p>

- **`akua`** is the one program you install. It holds the keys, connects the machines, takes deploys and starts the other half, which it carries inside.
- **[cello](https://github.com/ryuzcorp/cello)** runs the code: Workers, Durable Objects, KV, D1, R2, Queues, Cron. It decides which machine an object lives on and copies its writes.
- **The disks** of your machines keep the data. As soon as there are two, every write is on both before it counts.
- **Scripts** do the rest. Even the door that every request passes is one.

**Closed until you open it.** Nothing in your cloud has a public address. You reach it through an encrypted connection that only your key opens.

**A version that does not start never gets in.** Each deploy is tried once where nobody sees it. If it fails there, the old version simply goes on.

**People and agents see the same.** `akua` says what runs, whether a machine may fail now and what to do next. `akua --json` says it to programs.

More pictures and the details: [architecture](docs/architecture.md).

## Where it stands

As of December 29, 2026.

- **Built and tested:** a cloud on one machine, without an account. More machines by invitation. A machine that suddenly fails. Many apps side by side with their own data, staging, WebSockets and Cron. Services that apps offer to each other. Rehearsed deploys. Private access by key.
- **Next:** your own machines as the only storage, with R2 or S3 as a copy if you want one, always encrypted. Taking a machine out in good order. Growing from whatever machine you started on.
- **Planned:** scripts that act on machines, and with them private networks, containers and Kubernetes. A public entrance with your own domain and your own rules. Clouds that sleep as a whole. Dangerous steps only with a fingerprint. Updates that nobody notices.

Kubernetes on top has worked in an experiment: a Worker started a whole cluster and kept its state in a Durable Object. It is not part of this repository yet.

**What you should know today**

- **One machine alone** runs on a Mac. **Several machines** need Linux and, until the next step is done, a bucket at R2 or S3 on which they agree. If it is out of reach for more than about five seconds, the apps stop until it is back.
- **What lies in that bucket is not encrypted yet.** Put nothing in it that must not leak.
- A Durable Object that has nothing to do stays in memory until memory gets tight.
- Nobody uses this in production, and it has not run on servers in a data center.
- The program still speaks German.

The whole list with limits and measurements: [status](docs/status.md).

## What belongs where

**In front:** Cloudflare, or any network like it. What the whole world should get fast belongs to the edge. What should be yours, or closed to everybody else, belongs here. The code is the same.

**On top:** everything you run. New things as Workers. Existing software in containers or in Kubernetes, once they are here.

**Somewhere else:** a public website for the whole world is simpler on Cloudflare itself. Software that needs a disk that stays is at home in a Kubernetes cluster or on a server of its own, today and maybe for good.

More about the neighbours, and when to take them instead: [what belongs where](docs/comparison.md).

## Read on

[Getting started](docs/getting-started.md) · [Operations](docs/operations.md) · [Architecture](docs/architecture.md) · [Security](docs/security.md) · [Status](docs/status.md) · [What belongs where](docs/comparison.md) · [Contributing](CONTRIBUTING.md)

## Standing on

akua is a small layer on the work of others. **[cello](https://github.com/ryuzcorp/cello)** by Ryuz Corp. does the hard part. It is based on **[celld](https://github.com/denoland/celld)** by Deno Land Inc. Both follow the programming model of Cloudflare, whose open **[workerd](https://github.com/cloudflare/workerd)** is the measure for compatibility. **[iroh](https://github.com/n0-computer/iroh)** by n0 connects the machines. None of them is involved in this project or endorses it.

## License

`cello/` is under the [Apache License 2.0](cello/LICENSE), see its [NOTICE](cello/NOTICE). We changed it: [what and why](docs/cello-changes.md), [which files](cello/MODIFICATIONS.md). For everything else the license is **not decided yet**. Until it is, no permission to use, copy or change it is given.
