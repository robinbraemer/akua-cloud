# akua and the runtime are two programs

Three reasons for a wall between two parts, and no fourth.

## The question

You install one file. Inside are two programs: akua, which connects and guards, and [cello](https://github.com/ryuzcorp/cello), which runs your code. Why not make one out of them? It would be simpler.

## What we chose

**One file, one version, two processes.** akua carries the runtime inside itself, puts it on the disk and starts it.

> Picture: Every machine is the same inside: cello runs your code, akua connects, guards and starts it, the disk keeps the data, copied. Everything else stands on top as scripts.

A wall costs something every day. So we build one only for one of three reasons:

1. **Safety.** If somebody takes over the one part, there is something they must not get.
2. **Failure and updates.** One has to go on while the other dies or starts anew.
3. **You should be able to change it.** Then it is a script on top.

"Because somebody else wrote it" is not among them. We change cello as if it were ours.

## Why here

All that is left are the first two, and both hold.

- **The runtime executes the code of others.** Even your own app has packages in it that you have never read. If one breaks out, the key of the machine should not lie in the same memory.
- **The runtime ends itself on purpose,** when it can no longer prove that its objects belong to it. That is right. But exactly then you need the part with which you look and repair.
- **It has to be replaced often.** It contains V8, the engine of Chrome, which regularly gets security fixes. If both were one, each fix would also cut every line between your machines.

## What others do

- **Cloudflare** is stricter. The process with the Workers [may use neither files nor the network](https://developers.cloudflare.com/workers/reference/security-model/) and talks only to helpers on the same machine. It never sees the keys for HTTPS.
- **[k0s](https://docs.k0sproject.io/stable/)** ships a whole Kubernetes as one file, and starts its parts as separate processes.

## What we give up

A little speed and memory, and a second thing that has to be watched. In our tests the runtime needs about 40 MB when idle.

## Where it stands

The two processes are there. The wall between them is still low: both run as the same Linux user, so somebody who breaks out of the runtime could read the key. [Known gaps](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#known-gaps)

[coming] A user of its own for the runtime, and a sandbox around it. In an experiment the sandbox hid the key and cost no speed we could measure.

## What would change our mind

If the runtime no longer ran code that we did not write. That will not happen, because it is its purpose.
