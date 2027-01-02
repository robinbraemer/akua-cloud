# Containers without Docker

**coming**: Decided, and not built yet. This page shows how it will be.

Your machines get containerd and a small service of ours, and no Docker.

## The question

Our runtime can already start containers. For that it talks to Docker. So do your machines need Docker?

## What we chose

**No.** On the machines there will be [containerd](https://github.com/containerd/containerd), the part that really starts containers, and a small service of ours in front of it. The runtime asks that service, and only for things like: the container of this class, for this object.

You go on building images with Docker, or with anything else. They are the same images.

## Why

- **Whoever may talk to Docker owns the machine.** One call is enough to start a container that sees the whole disk. Our runtime executes the code of others, so it must not have that key. The small service looks up by itself what the app was given, and cannot be talked into more.
- **Walls are containerd's business.** gVisor and Kata, which put [stronger walls](https://robinbraemer.github.io/akua-cloud/how-it-works/containers.md#the-wall-around-it) around a container, are plugged in there [by their name](https://github.com/containerd/containerd/blob/main/docs/runtime-v2.md).
- **Fewer parts.** Docker brings networks, volumes, building and a command line. None of that would be used.

## What others do

**Kubernetes** went the same way. It [stopped using Docker](https://kubernetes.io/blog/2020/12/02/dont-panic-kubernetes-and-docker/) to run containers and talks to containerd or something like it. Images made with Docker went on working.

## What we give up

- **We have to write the service ourselves,** and it has to be good, because it holds the dangerous key. The hard parts will be the network of the containers, and commands that you type into while they run.
- **`docker ps` shows nothing** on these machines. We need an answer of our own to "what is running here".

## Where it stands

Decided, and not built. We looked at Podman as well. It does without a service that runs all the time, but it does not go together with Kata, and with that the strongest wall would be gone.

## What would change our mind

If a finished service did exactly this: a few calls, nothing more, and safe to put in front of strangers.
