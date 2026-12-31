<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/hero-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/hero-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-dark.svg">
  <img width="100%" src="docs/images/hero.svg" alt="You already own a cloud. Switch it on. At the bottom are your machines, from a small computer on a desk to a rack, all with the same program. A big switch, akua up, is on. Above them stands one cloud, and in it are your apps: a shop, a team chat, orders. Two more, deploy and access, will run the cloud itself. They are dashed, because they are still coming.">
</picture>
</p>

**akua makes one private cloud out of the computers you already have.** You start the same program on each of them. Your apps run in that cloud and not on one machine, so when a machine dies, another one carries on.

```sh
akua up      # this is a cloud now
akua deploy  # your app is online in it
akua open    # only you can see it
```

A cloud used to be a place you rent. Now it's a program you start. Write your apps the way you do for Cloudflare Workers, and change them whenever you like, by hand or by asking your AI agent.

*Early days: made for trying out, not for production yet. [Where it stands](#where-it-stands).*

## Just add machines.

**Start with one.** There is no download yet, so you build it once. For now this first machine is a Mac with Apple silicon, [Rust](https://rustup.rs) and the Xcode command line tools. The first build took us about seven minutes and 3 GB of disk, because a JavaScript engine is part of it.

```sh
git clone git@github.com:robinbraemer/akua-cloud.git && cd akua-cloud
sh scripts/build.sh
export PATH="$PWD/akua/target/release:$PATH"

akua up
akua deploy examples/guestbook
akua open guestbook
```

That is a whole cloud, with storage that survives a crash. No account, no questions. [Getting started](docs/getting-started.md) goes on from here, up to an app of your own.

**Add more when you want to.** Every machine runs the same program, and none of them is in charge. A new one joins with a single line that `akua invite` prints for you. While two run, a write only counts once both have it. For now several machines need Linux and a storage bucket at R2 or S3, and a cloud that starts on a Mac stays on that Mac. [Step by step](docs/guides/machines.md).

There is no home edition and no enterprise edition. It's meant to be the same thing at your desk and in the rack.

## And if one dies?

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/failure-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/failure-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/failure-dark.svg">
  <img width="100%" src="docs/images/failure.svg" alt="The Akua shark swims off with the power cord of a small computer. The guestbook that ran there carries on at the machine next to it. 4,563 orders confirmed, 0 missing afterwards, longest pause 6.2 seconds.">
</picture>
</p>

Sharks almost never bite internet cables. People trip over them all the time.

So we took away one machine at a time while orders kept coming in: network off, programs killed, machine switched off. Everything that had been confirmed was still there, and after a few seconds the other machine carried on. That was a cloud of two virtual machines on one computer, and not a real power cut yet. [How we measured](docs/status.md#measurements).

Afterwards there is nothing to repair. Switch the machine back on, and it joins again by itself.

## The rest is yours to build

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/images/on-top-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/images/on-top-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/on-top-dark.svg">
  <img width="100%" src="docs/images/on-top.svg" alt="A row of machines is the ground. On it stand your app and a database, drawn solid, because they work today. A private network, a front door, containers and Kubernetes have dashed lines, because they are still ahead.">
</picture>
</p>

Other clouds come with a list of services. Here a service is a script, and you can write one before lunch. This is the heart of a database service:

```js
export class Database extends DurableObject {
  query(sql, ...values) {
    return this.ctx.storage.sql.exec(sql, ...values).toArray();
  }
}
```

Add a function that others may call, deploy it, and every app in your cloud can have as many databases as it likes:

```js
await env.DB.query("orders", "INSERT INTO orders (item) VALUES (?)", "one cloud");
```

Both halves are in the box: [`examples/database`](examples/database) and [`examples/orders`](examples/orders). [How to use them](docs/guides/shared-database.md).

Private networks, a front door for the public, containers and even Kubernetes are meant to work the same way: scripts on top that you can read, change or throw out. The base stays small. It connects machines, runs code and keeps data. [How it works](docs/architecture.md).

## Where it stands

| Works today | Comes next |
| --- | --- |
| A cloud on one Mac, without an account | A download |
| More machines by invitation, on Linux | Your own disks as the only storage, no bucket |
| A machine that dies without warning | Growing from the Mac you started on |
| Many apps side by side, each with its own data | Taking a machine out in good order |
| Services that your apps share | Secrets, backups, logs by command |
| Most of Cloudflare Workers: [the list](docs/reference/workers.md) | Later: your own domain, private networks, containers, Kubernetes |

**Before you rely on it:**

- **Tested on one Mac and on virtual machines.** Never in a data center, never with different kinds of computers in one cloud.
- **Confirmed writes can still get lost** in two cases we know: two machines go down together, or the data on the disk of one gets damaged. [What we measured](docs/status.md#known-limits).
- **A machine that was once part of your cloud cannot be shut out.** [What that means](docs/security.md#known-gaps).
- **Several machines still need a bucket at R2 or S3.** What lies in it is not encrypted yet, so put nothing in there that must not leak. Doing without it is the [next step](docs/status.md#roadmap).
- **The program still speaks German.** We're on it.

All of it, with limits and numbers: [status](docs/status.md).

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
