# No volumes

Any machine may go at any time, so nothing that counts may hang on one disk.

## The question

Almost every program that stores something expects a folder that stays. Clouds call it a volume. Why is there none here?

## What we chose

**There is no folder that stays.** What counts is in an object, a database, a KV namespace or a bucket. All of these are copied, and all of them open on another machine when theirs dies.

> Picture: One thing, one object. Three shops, each with a program and a database of its own. Two of them sleep, because nobody needs them now. When a machine dies, its objects go on at another one.

An app may write files to `/tmp`. They are gone when the request is answered. The disk of a [container](https://robinbraemer.github.io/akua-cloud/how-it-works/containers.md) will live longer, but only until the container sleeps.

## Why

A folder lies on a disk, and the disk is in one machine. From then on everything has to go around it:

- **The machine may not die.** What was the point of the others?
- **The program cannot move.** It has to run where its folder is, even if that machine is full.
- **Copying does not help much.** A folder has no moment at which it is complete. If you copy it while a program writes, you may get half a change.

An object has such a moment, because every write goes through one place. That is why it can be copied, and a folder cannot.

## What others do

- **Fly.io** says it openly: a volume is [tied to the hardware](https://docs.fly.io/volumes/overview), and if that disk fails, this instance of your app goes down. They advise two of them, and your app has to copy between them.
- **Kubernetes** has [volumes](https://kubernetes.io/docs/concepts/storage/persistent-volumes/) that outlive a program. Whether they outlive a machine depends on the storage behind them.
- **Cloudflare** [begins with a fresh disk](https://developers.cloudflare.com/containers/faq/) each time a container starts.
- **Neon** shows that it works even for Postgres. The part that calculates keeps nothing, and a change counts [when several others have it](https://neon.com/docs/introduction/architecture-overview).

## What we give up

**Finished databases do not simply run here.** Postgres, MySQL, anything with a data folder. For Postgres we want the way Neon goes, and that is [planned](https://robinbraemer.github.io/akua-cloud/status.md#roadmap), not done. Until then there is SQLite in every object, and D1.

If you need volumes today, take Kubernetes for that part. In a [Kubernetes as an app](https://robinbraemer.github.io/akua-cloud/status.md#tried-in-experiments) volumes are the business of that cluster.

## What would change our mind

Not a folder on one disk. But a disk that several machines keep together, fast enough for a database, could be offered by an app on top. The base would still have none.
