# Write programs, not server files

An app is a script with objects, and not a list of pods, disks and services.

## The question

What do you hand over when you want something to run? A description of servers, or just the program?

## What we chose

**You hand over a program.** Where it runs, on how many machines, and what happens when one dies is not in it.

A counter that survives the death of a machine, everything included:

```js title="index.js"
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
    return new Response(`${await env.COUNTER.getByName("home").visit()}\n`);
  },
};
```

Next to it lie a few lines of settings: its name, and that `Counter` is an object. On servers the same thing needs a program, a database, a disk for the database, a connection between the two, a copy, and a plan for the day a machine is gone.

## Why

- **There is less that can be wrong.** A number of copies that nobody wrote down cannot be too small.
- **An agent can do it.** Twenty lines fit into one look. Whoever changes them sees all of it.
- **It costs nothing while nobody comes.** An object that has nothing to do falls asleep, and the next visitor wakes it.

## What others do

- **[Cloudflare Workers](https://developers.cloudflare.com/workers/)** invented this form, and we took it as it is.
- **[Kubernetes](https://kubernetes.io/docs/concepts/overview/)** describes itself as a platform for containers and services. It runs almost any software. In return, you say how.

## What we give up

**Software that already exists does not simply move in.** A program with its own disk, a Helm chart, a WordPress: for those Kubernetes is the easier way, and we do not try to rebuild it. [Containers](https://robinbraemer.github.io/akua-cloud/how-it-works/containers.md) will come for the part that cannot be a script. A whole [Kubernetes as an app](https://robinbraemer.github.io/akua-cloud/status.md#tried-in-experiments) ran in an experiment.

You also have to learn to think in [objects](https://robinbraemer.github.io/akua-cloud/how-it-works/app-object-data.md). It is a small idea, but a new one for most people.

## What would change our mind

If most of what people want to run turned out to be finished software in containers. Then containers would have to be the first thing here, and not the second.
