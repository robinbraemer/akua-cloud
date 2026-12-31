<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/hero-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/hero-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-dark.svg">
  <img width="100%" src="docs/images/hero.svg" alt="You already own a cloud. Switch it on. At the bottom are your machines, from a small computer on a desk to a rack, all with the same program. A big switch, akua up, is on. Above them stands one cloud, and in it are your apps: a shop, a team chat, orders. Two more, access and scaling, will manage the cloud itself. They are dashed, because they are still coming.">
</picture>
</p>

**akua makes one private cloud out of the computers you already have.** You start the same program on each of them. Your apps run in that cloud and not on one machine, so when a machine dies, another one carries on.

```sh
akua up      # this is a cloud now
akua deploy  # your app runs in it
akua open    # see it in your browser
```

**To try it today:** one Mac with Apple silicon is a whole cloud, without any account. Several machines have to run Linux for now and share a storage bucket at R2 or S3. It runs apps written in JavaScript, no Docker images yet.

*Early days: made for trying out, not for production yet. [Where it stands](#where-it-stands). This sign, or a dashed line in a picture, means planned, not working yet:* <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle">

A cloud used to be a place you rent. Now it's a program you start. Write your apps the way you do for Cloudflare Workers, and change them whenever you like, by hand or by asking your AI agent.

## Go on, pull the plug.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/failure-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/failure-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/failure-dark.svg">
  <img width="100%" src="docs/images/failure.svg" alt="The Akua shark swims off with the power cord of a small computer, which is dark now. The guestbook that ran there carries on at the machine next to it. 4,563 orders confirmed, 0 missing afterwards, longest pause 6.2 seconds.">
</picture>
</p>

Sharks almost never bite internet cables. People trip over them all the time. So we took one of two machines away while orders kept coming in: network off, programs killed, machine switched off.

**And the data?** While two machines run, an order only counts as confirmed once both have it. So whichever one is left already holds everything, and there is nothing to restore. Switch the other one back on, and it joins again by itself.

This was one run on two virtual machines, not a real power cut yet. Losing both at once, or a damaged disk, is too much today: then confirmed orders can be missing. [What happens in a failure](docs/architecture.md#a-failure) · [How we measured](docs/status.md#measurements)

## What you get

**An app is a folder.** This is a whole one, next to a line of [settings](docs/getting-started.md#5-write-your-own). `akua deploy` puts it into your cloud, and only you can open it.

```js
export default {
  fetch: () => new Response("Hello from my own cloud\n"),
};
```

**Its data lives right next to it.** No database to set up, no connection string. We killed the program the hard way between two visits, and it went on counting.

```js
export class Counter extends DurableObject {
  visit() {
    const visits = (this.ctx.storage.kv.get("visits") ?? 0) + 1;
    this.ctx.storage.kv.put("visits", visits);
    return visits;
  }
}
```

**An app can serve the others.** Then it's a service, and you can write one before lunch. [Our database](examples/database) has about ten lines, and with it every app can have as many databases as it likes.

```js
await env.DB.query("orders", "INSERT INTO orders (item) VALUES (?)", "one cloud");
```

**Your agent finds its way.** It uses the same five commands as you, and `akua --json` tells it what runs and what is to do.

```sh
akua --json   # what runs, may a machine fail, what is there to do
```

All of this runs today.

## How it works

There are only two things in it: a few primitives, and apps.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/layers-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/layers-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/layers-dark.svg">
  <img width="100%" src="docs/images/layers.svg" alt="Three layers. At the bottom a few primitives: run code, keep data, connect machines. On top the apps people use: a shop, a team chat, orders. In between, dashed because they are still coming, the apps that manage the cloud itself: releases, access, scaling.">
</picture>
</p>

**The primitives** run code, keep data and connect machines. Everything leans on them, so there are few of them and they rarely change. Every machine has them all, and none is in charge.

**Everything else is meant to be an app.** Some are for people: the shop, the team chat. Others will manage the cloud itself: who may do what, how a new version goes live, when to add a server. <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> You will get simple ones that work from the start, and you will be able to change or replace every one. [Look inside](docs/architecture.md)

## One sentence is enough

<img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> Say you want to see every new version before your visitors do. You will tell your agent, once:

> From now on, show me every new version first.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/change-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/change-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/change-dark.svg">
  <img width="100%" src="docs/images/change.svg" alt="You tell your agent: from now on, show me every new version first. It adds two lines to releases.js, the app that handles every new version. It shows you the new guestbook. You say yes, and it goes live. Dashed, because this is still coming.">
</picture>
</p>

Two lines will change in one small app, and your whole cloud will behave differently. No feature request, no waiting for us.

## What becomes possible

We won't build all of this into akua. Most of it will be apps: take one, change it, or write your own.

**Your own GitHub.** <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> Your code will live next to the app. When you push, an app of yours will build it, test it and show a preview. Your team works another way? Change that app.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/code-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/code-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/code-dark.svg">
  <img width="100%" src="docs/images/code.svg" alt="You push a commit. An app called push.js builds and tests it and makes a preview for the branch. On your team's own page every branch is listed: main is live, new-prices has a preview, dark-mode has a failing test. Dashed, because this is still coming.">
</picture>
</p>

**And six more** that we can't wait to see:

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/possible-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/possible-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/possible-dark.svg">
  <img width="100%" src="docs/images/possible.svg" alt="Six things your cloud could do, all of them still coming. Start on your laptop: add a server when it grows, then take the laptop out. Self-ordering servers: two more on a busy night, gone in the morning. Kubernetes that sleeps: a whole cluster that wakes up when you need it. Your software in your customer's cloud: you propose the update, they say yes. Yesterday's error, again: with the code and data of that moment. One private network: the laptop, the office and the servers, as if in one room.">
</picture>
</p>

## Try it yourself

There is no download yet, so you build it once, on a Mac with Apple silicon. You need [Rust](https://rustup.rs) and the Xcode command line tools. It took us about seven minutes and 3 GB of disk, because a JavaScript engine is part of it.

```sh
git clone git@github.com:robinbraemer/akua-cloud.git && cd akua-cloud
sh scripts/build.sh
export PATH="$PWD/akua/target/release:$PATH"

akua up
akua deploy examples/guestbook
akua open guestbook
```

That is a whole cloud, with storage that survives a crash. No account, no questions. [Getting started](docs/getting-started.md) goes on from here, up to an app of your own. For more than one machine: [step by step](docs/guides/machines.md).

## Where it stands

| What you have | What you can do with it |
| --- | --- |
| **One Mac** with Apple silicon | A whole cloud, today |
| **Several Linux machines** and a bucket at R2 or S3 | One cloud that survives a dead machine, today. Tried on ARM virtual machines, with a small S3 server of our own |
| **A Mac and Linux machines** together | <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> Today each is a cloud of its own |
| **Several machines, no bucket** | <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> Your own disks as the only storage. This is what we work on now |
| **A Raspberry Pi** | Nobody has tried it yet |
| **Docker images** | <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> Containers, as an app on top |
| **Visitors from the internet** | <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> A public address. Today only you can open your apps |

**Before you rely on it:**

- **Tested on one Mac and on virtual machines.** Never in a data center, never with different kinds of computers in one cloud.
- **Confirmed writes can still get lost** in a few cases we know. The worst two: two machines go down together, or the data on the disk of one gets damaged. [All of them](docs/status.md#known-limits).
- **A machine that was once part of your cloud cannot be shut out.** [What that means](docs/security.md#known-gaps).
- **What lies in the bucket is not encrypted yet.** Put nothing in there that must not leak.
- **The program still speaks German.** We're on it.

What works, what comes next and every number: [status](docs/status.md).

## Documentation

| | |
| --- | --- |
| **[Get started](docs/getting-started.md)** | From nothing to your own app |
| **[Guides](docs/README.md#i-want-to)** | One task each: your own project, staging, a shared database, more machines, logs |
| **Look it up** | [Commands](docs/reference/commands.md) · [Workers features](docs/reference/workers.md) · [Files, ports and limits](docs/reference/files.md) · [Troubleshooting](docs/troubleshooting.md) |
| **Understand it** | [How it works](docs/architecture.md) · [Security](docs/security.md) · [What belongs where](docs/comparison.md) · [Status](docs/status.md) |
| **Take part** | [Contributing](CONTRIBUTING.md) · [Examples](examples) |

## Thanks

[cello](https://github.com/ryuzcorp/cello) by Ryuz Corp. runs the code and does the hard part. It stands on [celld](https://github.com/denoland/celld) by Deno Land. [iroh](https://github.com/n0-computer/iroh) by n0 connects the machines. The programming model is Cloudflare's, and their open [workerd](https://github.com/cloudflare/workerd) is what we measure ourselves against. None of them is involved in this project or endorses it.

## License

`cello/` is under the [Apache License 2.0](cello/LICENSE), see its [NOTICE](cello/NOTICE). We changed it: [what and why](docs/cello-changes.md), [which files](cello/MODIFICATIONS.md). For everything else the license is **not decided yet**. Until it is, no permission to use, copy or change it is given.
