# Saved means two have it

When a write counts, and what that costs.

## The question

A customer orders, and the shop says "thank you". From that moment the order has to exist, whatever happens. When may the shop say it?

## What we chose

**Only when a second place has the order.** That is the disk of another machine, or the bucket outside. Until then the answer waits. Your app does not have to do anything for it.

> Picture: While both machines run, a write counts once both have it. One machine drops out and requests wait. About six seconds later the other machine carries on, with everything that counted.

On a single Mac there is no second place. There it counts when it is really on the disk, and not only in its cache.

## Why

A fast answer that turns out to be wrong is the most expensive kind. Nobody notices it when it happens. You find out weeks later, from a customer who has a confirmation and no parcel.

The order of things is also what makes it safe that machines die. The other one does not have to guess what was confirmed. It has it.

## What it costs

- **Time for each write.** On a Mac it was about 6 ms, one after another. Between two machines it is the way there and back, plus their disk. [Our measurements](https://robinbraemer.github.io/akua-cloud/status.md#measurements)
- **When only one machine is left,** every write goes to the bucket first. That should be slower. We have not measured how much.
- **If there is no second place at all,** nothing is confirmed. The shop stops, instead of making promises.

## What others do

- **Cloudflare** sends each change to [five other machines](https://blog.cloudflare.com/sqlite-in-durable-objects/) and confirms when three have it.
- **Google Spanner** waits for [a majority of the copies](https://docs.cloud.google.com/spanner/docs/replication).
- **PostgreSQL** with a copy on a second server answers, [unless you change it](https://www.postgresql.org/docs/current/warm-standby.html), when its own disk has it, and copies afterwards. That is faster, and the last moment before a crash can be missing.

## What we give up

Two is not a majority. If both machines die and only one comes back, it cannot know whether the other one had more. It waits five minutes, then goes on alone and tells you. In our tests 2 of 9,173 confirmed writes were missing in one such run, and 245 of 885 in another. [Known limits](https://robinbraemer.github.io/akua-cloud/status.md#known-limits)

## What would change our mind

Nothing about the rule itself. The number may grow: with three machines of your own, a majority can decide, and then there is nothing to guess. That is the plan for [your own storage](https://robinbraemer.github.io/akua-cloud/decisions/own-storage.md).
