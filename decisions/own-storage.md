# Your machines keep the data

**coming**: Decided, and not built yet. This page shows how it will be.

Why the rented bucket stops being necessary, and why we write this part ourselves.

## The question

Today a cloud of several machines needs a bucket at a provider. There is the data, and there it is decided which machine owns which object. If the bucket is out of reach for five seconds, all apps stop.

You have three machines of your own. Why should they stop because somebody else has a problem?

## What we chose

**The machines keep all data themselves and decide by majority.** A bucket becomes a copy that you may have, encrypted.

| You have | What it will be like |
| --- | --- |
| **One&nbsp;machine** | The data is on its disk. If it dies, the apps wait |
| **Two** | Both have everything. If one dies, nothing is lost, but writing stops, because one of two is no majority. So we will advise a third one, or a bucket |
| **Three&nbsp;or&nbsp;more** | One may die, and everything goes on. No provider is needed |

It begins with the first machine. So a second one is only "one more", and no data has to move.

## Why

- **It is your cloud.** One that needs an account somewhere else is only half yours.
- **Some houses have no line to the outside.** A hospital or a factory [cannot rent a bucket](https://robinbraemer.github.io/akua-cloud/run/without-internet.md).
- **One thing less can fail,** and one bill less comes.

## Why we write it ourselves

Not gladly. Whoever loses data here loses it for good, so we looked for something finished first:

- **RustFS** [cannot grow](https://docs.rustfs.com/en/operations/cluster-lifecycle) from one machine with one disk to three.
- **Garage** cannot say "only if nobody was faster", and [says so itself](https://garagehq.deuxfleurs.fr/documentation/reference-manual/known-issues/). That is the one thing we need to decide who owns an object.
- **MinIO** is [no longer maintained](https://github.com/minio/minio).
- **etcd** is made for [small notes](https://etcd.io/docs/v3.6/dev-guide/limit/), not for the data of your apps, and would be one more program on each machine.

What we do not write ourselves is the voting. For that there is a method, [Raft](https://github.com/etcd-io/raft), that many systems rely on, and a finished library for it. Our own part is about 2,000 lines around it.

## What others do

- **[CockroachDB](https://docs.cockroachlabs.com/docs/stable/architecture/replication-layer)** decides by majority too, with the same method, and needs three machines for it.
- **[Google Spanner](https://docs.cloud.google.com/spanner/docs/replication)** the same, across cities.
- **A bucket as referee** is the simpler way, and it is what we do today. Others who do it know the weak spot: [seven seconds of trouble](https://github.com/denoland/celld/issues/264) at the storage provider, and all machines stopped at once. Even the big ones have such days: [Cloudflare's R2](https://blog.cloudflare.com/cloudflare-incident-march-21-2025/) took no writes for more than an hour in March 2025.

## What we give up

- **We have to look after the most delicate part of the cloud,** for good.
- **Two machines alone are worse off than with a bucket.**
- **Every machine holds everything** at first. More room through more machines comes later, when there are four or more.

## Where it stands

[tried] It ran in an experiment, and the runtime and akua ran on top of it. In one series of tests we disturbed it 184 times, for example by killing machines or cutting them off. Of 23,286 confirmed writes, none was missing. All of it on one Mac, and not on real servers.

[coming] It is not in akua yet. One thing we know and have not solved: if a disk hangs without dying, the objects on that machine wait until it moves again.

## What would change our mind

If our own part grew far beyond these 2,000 lines, or if large files did not work with it. Then we would look again for something finished. For terabytes of video there should be a service on top anyway.
