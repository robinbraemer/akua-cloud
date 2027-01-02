# The app says what, the cloud says how

**coming**: Decided, and not built yet. This page shows how it will be.

An app only names its container. The owner of the cloud decides where it runs, and behind which wall.

## The question

An app needs a container to convert videos. Somebody has to say which machine takes it, whether it gets a virtual machine of its own, and when it sleeps. Should that stand in the app?

## What we chose

**The app says: this image, this big. Everything else is said by the cloud it runs in.**

> Picture: The same app, unchanged, in two clouds. In yours its container starts next to it on the same machine. In the cloud of your customer the same container starts on another machine, inside a small virtual machine. The app does not know the difference.

The line between the two is a handful of calls: start, look, stop. In front stands Cloudflare's API, which many people know. Behind it stands a script of the owner, or the one that comes with akua. [How it works](https://robinbraemer.github.io/akua-cloud/how-it-works/containers.md)

We first had it the other way round, and the app was to name the kind of virtual machine. But think of an app that you sell to a hospital. You do not know its machines, and the hospital decides what may run on them.

## Why

- **The same app runs in every cloud.** Whoever writes it does not know the machines of the others.
- **Whoever carries the risk decides.** If strangers use your cloud, you choose the wall, and no app can loosen it.
- **It can become better later.** A new kind of wall is a change in one script, not in fifty apps.

## What others do

- **[Cloudflare](https://developers.cloudflare.com/containers/concepts/architecture/)** puts every container into a small virtual machine of its own. The app cannot choose, and neither can you.
- **Kubernetes** lets the one who describes the app [name the kind of wall](https://kubernetes.io/docs/concepts/containers/runtime-class/). Rules of the cluster can restrict that.

## What we give up

- **An app cannot insist.** If it only works with a graphics card, it can say so, and the cloud may still say no.
- **Mistakes are harder to find.** "It runs in my cloud" is then a real answer.
- **The script can break.** Then no new container starts. Those that run go on.

## Where it stands

[tried] Cloudflare's own package for containers ran unchanged against a script that chose the machine. The machines and the containers were only imitated. The rest is not built.

## What would change our mind

If many apps needed something that does not fit into "this image, this big". Then "what" would get another word. "How" would stay with the cloud.
