# What belongs where

akua does not want to replace what you know. Most of it has a place here: some things stand in front, most stand on top, and some are better off somewhere else, and then we say so. Facts about others link to their own pages, read on December 29, 2026.

## In front: Cloudflare

A cloud of your own has a few places in the world. Cloudflare has [348 cities](https://www.cloudflare.com/network/), and it absorbs attacks. So let it do what only it can do, and keep behind it what should be yours: the data, the internal tools, the part that must not leave the building.

Because both speak the same language, a part can move from one side to the other without being written again. What cello does not know of Cloudflare is refused when you deploy. The [list of supported services](../cello/README.md#supported-cloudflare-services--apis) is long, but not complete.

The way in from the public internet is [planned](status.md#roadmap). Until then, everything here is private.

## On top: everything you run

| | What it is here | Today |
| --- | --- | --- |
| **Apps** | Workers and Durable Objects, with their state as part of the program | works |
| **Services for your apps** | A Worker that offers functions to others, like the [database](../examples/database) in the examples | works |
| **The front door** | A Worker that every request passes and that says who may go where | a private one works, a public one is planned |
| **Postgres** | A service that keeps its data in the storage of the cloud instead of on one disk | planned |
| **Private networks** | A Durable Object that knows the members, and Linux on each machine that carries the packets | planned, the core was tried out by hand |
| **Containers** | Started by a script, behind a wall of their own, without a disk that stays | planned, cello can already do it |
| **Kubernetes** | A cluster as one more service, for software that wants one. As many as you need, and gone when you do not | worked in an experiment |

**Kubernetes and this fit together well.** Kubernetes needs a base too: machines, a network, a place for the state of its control plane, somebody who replaces what fails. That is the job of the base here. In our experiment a Worker started a whole cluster and kept its state in a Durable Object. A cluster then is something you ask for, not something you begin with.

**Volumes belong to the cluster, not to the base.** A volume ties a program to a machine, and here any machine may go. Inside a cluster you can use whatever storage Kubernetes offers.

## Somewhere else: when to take something different

- **You run a public site and want no servers at all.** Take [Cloudflare Workers](https://developers.cloudflare.com/workers/) itself, [Vercel](https://vercel.com/docs) for frameworks such as Next.js, or [Fly.io](https://fly.io/docs/) for containers close to people.
- **You have software in containers today, with databases and disks.** Take a Kubernetes cluster as you know it, or [Coolify](https://coolify.io/docs/get-started/introduction) or [Dokku](https://dokku.com/docs/deployment/application-deployment/) on a server. They have dashboards, domains and years of practice.
- **You want only the runtime.** [workerd](https://github.com/cloudflare/workerd) is the one Cloudflare itself uses. It can [form a cluster over a bucket](https://github.com/cloudflare/workerd#clustering-experimental) as an experiment, in a private network that you bring. [cello](https://github.com/ryuzcorp/cello) alone gives you what runs inside akua, with more settings, and leaves [the network](https://cello.ryuzcorp.com/guides/run-fleet) and the rollout to you.
- **You need it in production now.** Then take any of them, just not this. See [status](status.md).
