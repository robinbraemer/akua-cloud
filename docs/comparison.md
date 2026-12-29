# Comparison

akua is new and small. Most of what follows is more mature, and often the better choice. Facts about others link to their own pages, read on December 29, 2026.

## Cloudflare Workers

**Take Cloudflare** for almost any public website or API. It runs in [348 cities](https://www.cloudflare.com/network/), absorbs attacks, and there are no servers to look after. Data is [encrypted at rest](https://developers.cloudflare.com/durable-objects/reference/data-security/), which akua cannot do yet.

**Take akua** if the code and data should stay on machines you control, or for internal tools that nobody outside should reach. Both together make sense: fast and public there, private here. The same Worker project can run in both places.

## workerd

The closest relative: the open-source runtime of Cloudflare itself. It can form [a cluster over a bucket](https://github.com/cloudflare/workerd#clustering-experimental) as well, with one owner for each Durable Object. That is marked experimental, like its support for KV, D1, R2 and queues.

**Take workerd** if you want the original behavior from its makers, or Windows, and like to build the rest yourself.

**What akua adds:** servers join with an invitation, and traffic between them is encrypted. With workerd, [peer traffic is unencrypted](https://github.com/cloudflare/workerd#clustering-experimental) and belongs in a private network. In akua a write is confirmed by a second server, in workerd it waits for the bucket.

## cello

It is the engine inside akua, and most of what you read here about Durable Objects is its work.

**Take cello alone** if you have a private network, a way to roll out programs and a proxy in front, and want its public listener, its containers or its settings.

**What akua adds:** encrypted links, where cello [asks for a private network](https://cello.ryuzcorp.com/guides/run-fleet). Joining with one command. Private access from the laptop. A rehearsal before every deploy. Any number of apps that do not know of each other. And a cloud on a Mac that is more than a development server.

## Kubernetes

**Take Kubernetes** if you run containers, have existing software with volumes or Helm charts, need its ecosystem, or have people who know it. akua cannot do any of this.

**Take akua** if what you write are Workers. Then a cluster is a lot of machinery for them: a highly available one needs [at least three control plane machines](https://kubernetes.io/docs/setup/production-environment/tools/kubeadm/ha-topology/) and etcd. State is a separate problem there, solved with [persistent volumes](https://kubernetes.io/docs/concepts/storage/persistent-volumes/) or a database. Here it is part of the program.

## Coolify and Dokku

**Take one of them** to host existing apps, databases and anything with a Dockerfile on your own server. [Coolify](https://coolify.io/docs/get-started/introduction) has a dashboard, domains and HTTPS. Dokku gives you [deploys with `git push`](https://dokku.com/docs/deployment/application-deployment/). akua has none of these.

**The difference** shows when a server dies. Coolify can run an app on several servers, but you provide the load balancer and the shared data, and [apps with persistent storage are excluded](https://coolify.io/docs/knowledge-base/internal/scalability). Dokku runs containers [directly on its host](https://dokku.com/docs/deployment/schedulers/scheduler-management/) unless you choose a scheduler such as k3s.

## Fly.io and Vercel

**Take Fly.io** for containers close to users without running servers. **Take Vercel** for web frameworks such as Next.js, with previews and [126 points of presence](https://vercel.com/docs/regions).

**The difference:** both are services on machines of others. On Fly.io a volume lives on one server and [is not replicated for you](https://fly.io/docs/volumes/overview/). In akua the copy is built in.

## When not to use akua

- You need it in production now.
- Visitors come from the internet. There is no public entrance yet.
- Your software is a container, or needs Postgres, Redis or a file system that stays.
- You want to run code of people you do not trust.
- Your users are all over the world and every millisecond counts.
- You must work without internet access. The servers need their bucket, and we have not tried one on the same premises beyond our tests.
