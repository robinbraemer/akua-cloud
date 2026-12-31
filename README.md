<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/hero-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/hero-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-dark.svg">
  <img width="100%" src="docs/images/hero.svg" alt="You already own a cloud. Switch it on. At the bottom are your machines, from a small computer on a desk to a rack, all with the same program. A big switch, akua up, is on. Above them stands one cloud, and in it are your apps, for example a shop, a team chat, orders. Two more, access and scaling, will manage the cloud itself. They are dashed, because they are still coming.">
</picture>
</p>

**akua makes one private cloud out of the computers you already have.** You start the same program on each of them. Your apps run in that cloud and not on one machine, so when a machine dies, another one carries on.

```sh
akua up      # this is a cloud now
akua deploy  # your app runs in it
akua open    # see it in your browser
```

**To try it today:** one Mac with Apple silicon is a whole cloud, and your data stays on it. Several machines have to run Linux and share a rented storage bucket at R2 or S3 for now. Your data is in there too, and not encrypted yet. Apps are written in JavaScript, no Docker images yet.

*Early days: made for trying out, not for production yet. [Where it stands](#where-it-stands). Two signs mark what is not in akua yet:* <img src="docs/images/tried.svg" alt="tried" height="18" align="absmiddle"> *ran in an [experiment](docs/status.md#tried-in-experiments),* <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> *is planned.*

## Go on, pull the plug.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/failure-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/failure-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/failure-dark.svg">
  <img width="100%" src="docs/images/failure.svg" alt="The Akua shark swims off with the power cord of a small computer, which is dark now. The app that ran there, orders, carries on at the machine next to it. 4,563 orders confirmed, 0 missing afterwards, longest pause 6.2 seconds: one run, two virtual machines.">
</picture>
</p>

Sharks almost never bite internet cables. People trip over them all the time. So we took one of two machines away while orders kept coming in: network off, programs killed, machine switched off.

**And the data?** While two machines run, an order only counts as confirmed once both have it. If one goes, the other adds these newest orders to what is already in the bucket, and carries on. Switch the first one back on, and it joins again by itself.

This was one run on two virtual machines, not a real power cut yet. We also took both down at once, and damaged the data on one of them. Nothing confirmed was missing, as long as both came back. [What happens in a failure](docs/architecture.md#a-failure) · [How we measured](docs/status.md#measurements)

## What you get

**An app is a folder.** You write it the way you do for Cloudflare Workers. This is a whole one, next to one line of [settings](docs/getting-started.md#5-write-your-own). `akua deploy` puts it into your cloud. Nobody can open it from outside, but programs on the same machine can.

```js
export default {
  fetch: () => new Response("Hello from my own cloud\n"),
};
```

**Its data lives right next to it.** No database to set up, no connection string. We killed the program the hard way between two visits, and it went on counting. This is all the code. The settings look like [these](examples/guestbook/wrangler.jsonc), with other names.

```js
import { DurableObject } from "cloudflare:workers";

export class Counter extends DurableObject {
  visit() {
    const visits = (this.ctx.storage.kv.get("visits") ?? 0) + 1;
    this.ctx.storage.kv.put("visits", visits);
    return visits;
  }
}

export default {
  async fetch(request, env) {
    const visits = await env.COUNTER.getByName("page").visit();
    return new Response(`Visit number ${visits}\n`);
  },
};
```

**An app can serve the others.** Then it's a service, and you can write one before lunch. [Our database service](examples/database) is about ten lines of code, and it gives every app as many databases as it likes. Once one of them has a table for orders:

```js
await env.DB.query("orders", "INSERT INTO orders (item) VALUES (?)", "one cloud");
```

**Your agent finds its way.** It uses the same commands as you, and it can ask your cloud how things are.

```sh
akua --json   # what is running, whether a machine can fail, what to do next
```

On a Mac it will suggest `akua invite`. Ignore that, it does not work there yet.

All of this runs today.

## How it works

There are only two things in it: a few primitives, and apps. The apps in the picture are examples. akua comes with none of them, but there are [three small ones](examples) to start from.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/layers-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/layers-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/layers-dark.svg">
  <img width="100%" src="docs/images/layers.svg" alt="Three layers. At the bottom a few primitives: run code, keep data, connect machines. On top the apps people use: a shop, a team chat, orders. These are only examples. In between are the apps that manage the cloud itself. One of them, releases, ran in an experiment. Access and scaling are dashed, because they are still coming.">
</picture>
</p>

**The primitives** run code, keep data and connect machines. Everything leans on them, so there are few of them and they rarely change. Every machine has them all, and none is in charge.

**Everything else is meant to be an app.** Some are for people: the shop, the team chat. Others will manage the cloud itself: who may do what, how a new version goes live, when to add a server. <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> You will get simple ones for access and new versions, and an example for adding servers. You will be able to change or replace each of them. [Look inside](docs/architecture.md)

## One sentence is enough

Say you want to see every new version before your visitors do. You will tell your agent, once:

> From now on, show me every new version first.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/change-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/change-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/change-dark.svg">
  <img width="100%" src="docs/images/change.svg" alt="You tell your agent: from now on, show me every new version first. It adds two lines to releases.js, the app that handles every new version. It shows you the new guestbook. You say yes, and it goes live. The app in the middle ran in an experiment. The rest is dashed, because it is still coming.">
</picture>
</p>

Two lines will change in one small app, and your whole cloud will behave differently. No feature request, no waiting for us.

<img src="docs/images/tried.svg" alt="tried" height="18" align="absmiddle"> The app in the middle ran in an experiment. It noted a preview, waited for the yes, and only then noted the new version as live, even though we killed it while it was waiting. <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> Still missing: the real preview, the real switch to live, and a yes that only you can give.

## What becomes possible

Most of this will not be part of akua. It will be apps: take one, change it, or write your own.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/possible-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/possible-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/possible-dark.svg">
  <img width="100%" src="docs/images/possible.svg" alt="Four things your cloud could do. Your own GitHub (ran in an experiment): Push, and an app tests it and shows a preview. Every branch got its own preview, and main went live only after a yes. Kubernetes, as an app (ran in an experiment): Start a cluster when you need one. On one server, not with akua yet: 465 of the 467 official conformance tests passed. Private networks (ran in an experiment): One for the shop, another for the office. Two networks with the same addresses shared two machines and stayed apart. Undo a bad day (coming): Put one database back to any earlier moment. Any moment of the last 30 days. So far, only the state from before an object moved is kept.">
</picture>
</p>

[What exactly ran](docs/status.md#tried-in-experiments), and what those experiments don't show. For fifteen ideas and how each could be built, see [Build your own ...](docs/build-your-own.md)

Further out: <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> Kubernetes that sleeps when nobody needs it, Postgres, servers that an app rents on a busy night, and starting on your laptop and taking it out later. [Roadmap](docs/status.md#roadmap)

## Try it yourself

There is no download yet, so you build it once, on a Mac with Apple silicon. You need [Rust](https://rustup.rs) and the Xcode command line tools. It took us about seven minutes and 3 GB of disk, because a JavaScript engine is part of it.

```sh
git clone https://github.com/robinbraemer/akua-cloud.git && cd akua-cloud
sh scripts/build.sh
export PATH="$PWD/akua/target/release:$PATH"

akua up
akua deploy examples/guestbook
akua open guestbook
```

That is a whole cloud, with storage that survives a crash. akua asks for no account. [Getting started](docs/getting-started.md) goes on from here, up to an app of your own. For more than one machine: [step by step](docs/guides/machines.md).

## Where it stands

| What about | Today |
| --- | --- |
| **One Mac** with Apple silicon | A whole cloud |
| **Several Linux machines** and a bucket at R2 or S3 | One cloud that survives a dead machine. Tested on ARM virtual machines, with a small S3 server of our own |
| **A Mac and Linux machines** together | <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> For now each is a cloud of its own |
| **Several machines, no bucket** | <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> Your own disks as the only storage. We are working on it now |
| **A Raspberry Pi** | Nobody has tried it yet |
| **Containers** | <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> Next to an object of an app. No Docker images today |
| **Visitors from the internet** | <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> A public address. For now nobody gets in from outside. Programs on the same machine do |
| **Passwords and API keys** for your apps | <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> There is no safe place for them yet |
| **A backup** | <img src="docs/images/coming.svg" alt="coming" height="18" align="absmiddle"> One command. For now you [copy a folder](docs/guides/backup.md) on a Mac |

**Before you rely on it:**

- **Tested on one Mac and on virtual machines.** Never in a data center, never with different kinds of computers in one cloud.
- **Confirmed writes can still get lost** in a few cases we know. The worst: two machines go down together, and one never comes back. akua tells you then. [All of them](docs/status.md#known-limits).
- **A machine that was once part of your cloud cannot be shut out.** [What that means](docs/security.md#known-gaps).
- **Without the bucket, everything stops.** With several machines, if it is out of reach for more than about five seconds, your apps wait until it is back.
- **The bucket is not encrypted yet.** With several machines, all your data is in there. Don't put in anything that must not leak.
- **The program still speaks German.** We're on it.

What works, what comes next and every number: [status](docs/status.md).

## Documentation

| You want to | Go to |
| --- | --- |
| **[Get started](docs/getting-started.md)** | From nothing to your own app |
| **[Follow a guide](docs/README.md#i-want-to)** | One task each: your own project, staging, a shared database, more machines, logs |
| **Look something up** | [Commands](docs/reference/commands.md) · [Workers features](docs/reference/workers.md) · [Files, ports and limits](docs/reference/files.md) · [Troubleshooting](docs/troubleshooting.md) |
| **Understand it** | [How it works](docs/architecture.md) · [Security](docs/security.md) · [What belongs where](docs/comparison.md) · [Status](docs/status.md) |
| **Take part** | [Contributing](CONTRIBUTING.md) · [Examples](examples) |

## Thanks

[cello](https://github.com/ryuzcorp/cello) by Ryuz Corp. runs the code and does the hard part. It stands on [celld](https://github.com/denoland/celld) by Deno Land. [iroh](https://github.com/n0-computer/iroh) by n0 connects the machines. The programming model is Cloudflare's, and their open [workerd](https://github.com/cloudflare/workerd) is what we measure ourselves against. None of them is involved in this project or endorses it.

## License

`cello/` is under the [Apache License 2.0](cello/LICENSE), see its [NOTICE](cello/NOTICE). We changed it: [what and why](docs/cello-changes.md), [which files](cello/MODIFICATIONS.md).

Everything else is under the [Fair Core License](LICENSE.md), `FCL-1.0-ALv2`. In short, and only the license itself counts:

- **Use it, change it, run your company on it.** That is free, also in production.
- **Ship it with your own product.** Also fine, as long as you sell your product and not a cloud.
- **Don't sell it as a competing product or cloud.**
- **Two years after we publish a version, it becomes Apache 2.0.**

Later there may be paid features for companies, unlocked with a key. Today there are none. This is not "open source" by the usual definition. The name for it is [fair source](https://fair.io).
