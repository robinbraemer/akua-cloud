# Apps never wait for the control plane

**coming**: Decided, and not built yet. This page shows how it will be.

The part that manages a cloud can break. When it does, nobody who visits your shop should notice.

## The question

Somebody has to decide which version is live, who may enter, and when to add a machine. In akua small apps will do that, and you can change them. So one day one of them will be broken, perhaps because you changed it.

What happens to the shop in that hour?

## What we chose

**A visitor never goes through an app that manages the cloud.** For everything a visitor needs, such an app decides beforehand and writes the result down. The door goes by what is written.

> Picture: Three steps. The app access writes its rule down before anybody needs it. When access is gone, the shop on the other machine goes on, and only new decisions wait. When it is back, new decisions are possible again.

Four rules follow from it:

1. **The door stands with the apps.** It finds the shop and asks nobody.
2. **Every machine keeps the last good answer on its disk,** with a number. It never goes back to a smaller one, unless the owner wants that.
3. **The apps that manage run apart from yours,** in a process of their own. A busy shop cannot take them down, and somebody who breaks out of the shop is not among them.
4. **The key of the owner works without any of them.** So nobody can lock you out of your own repair.

## Why

A shop has to be open all day. A decision about the shop is needed now and then. If the first waits for the second, you are only as reliable as the part that changes most often.

It also makes it safe to change things. Try a new rule on Friday evening. If it is wrong, the worst case is that nobody can deploy until you have fixed it. The shop goes on selling.

## What others do

- **Cloudflare** lost most of its control plane for hours in November 2023, when a data center had no power. Customers could not change their settings for a while, but [their traffic was not impacted](https://blog.cloudflare.com/post-mortem-on-cloudflare-control-plane-and-analytics-outage/). Afterwards they set out to make the control plane work without its core data centers too.
- **AWS** calls it [static stability](https://builder.aws.com/content/3K9SiqiJ369TGkkGzqPM95BuYWI/static-stability-using-availability-zones): when the control plane fails, everything that worked before goes on working. It may only miss what is new.
- **Kubernetes** lets programs of yours check each change before it happens. Its own guide [warns of loops](https://kubernetes.io/docs/concepts/cluster-administration/admission-webhooks-good-practices/#avoid-dependency-loops) in which such a program waits for itself.

## What we give up

- **A new rule does not hold everywhere at once.** A machine that is cut off learns later that you took a right away. So such a right will also run out by itself.
- **A second process on the machines that manage the cloud.** In our tests it needs about 40 MB of memory when idle.
- **Some apps do stand in the way, because you want them to.** If a private network of yours is an app and it is down, whoever uses that network waits.

## Where it stands

There are no apps that manage the cloud yet, so nothing is in the way today. The door already stands with the apps, and every machine has one. What is missing are the apps themselves and their own process. [coming]

One thing your apps do wait for: the storage. With several machines today that is a rented bucket, and [without it they stop](https://robinbraemer.github.io/akua-cloud/run/machines.md#about-the-bucket). We are moving it [onto your own machines](https://robinbraemer.github.io/akua-cloud/status.md#roadmap).

## And deploys, and commands on a machine?

The base never asks an app before it acts, otherwise it would depend on something that runs on top of it. [coming]

- **A deploy** goes to an app of yours, and that app decides each time. So a rule like "not on Fridays" will work.
- **A command on a machine** needs a yes once, when the line is opened. The app writes down who, where and until when. From then on the machine only reads that line.

Both, with an example: [who may do what](https://robinbraemer.github.io/akua-cloud/shape/who-may-do-what.md).
