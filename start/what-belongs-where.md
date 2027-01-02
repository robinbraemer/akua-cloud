# What belongs where

akua does not want to replace what you know. Facts about others link to their own pages, read on December 29, 2026.

| You want | Take |
| --- | --- |
| Internal tools and data on machines of your own | akua, once it is [ready](https://robinbraemer.github.io/akua-cloud/status.md). Today to try it out |
| A public site, and no servers at all | [Cloudflare Workers](https://developers.cloudflare.com/workers/), [Vercel](https://vercel.com/docs) for frameworks such as Next.js, or [Fly.io](https://fly.io/docs/) for containers close to people |
| Software in containers, with databases and disks | Kubernetes as you know it, or [Coolify](https://coolify.io/docs/get-started/introduction) or [Dokku](https://dokku.com/docs/deployment/application-deployment/) on a server. They have dashboards, domains and years of practice |
| Only the runtime | [cello](https://github.com/ryuzcorp/cello), which runs inside akua. Alone it has more settings, and leaves [the network](https://cello.ryuzcorp.com/guides/run-fleet) and the rollout to you. Or [workerd](https://github.com/cloudflare/workerd), the one Cloudflare uses |
| Anything in production now | Any of them, just not this |

## Together with Cloudflare

Cloudflare has [348 cities](https://www.cloudflare.com/network/) and absorbs attacks. A cloud of your own has a few places. So the public part can stay there, and what should be yours can run here: the data, the internal tools. Both speak the same language, so a part can move, as far as akua [knows what it uses](https://robinbraemer.github.io/akua-cloud/reference/workers.md). A way in from the public internet is [planned](https://robinbraemer.github.io/akua-cloud/status.md#roadmap).

## Together with Kubernetes

A cluster can be one more service on top: something you ask for, not something you begin with. That is [planned](https://robinbraemer.github.io/akua-cloud/status.md#roadmap), and a whole cluster already ran [in an experiment](https://robinbraemer.github.io/akua-cloud/status.md#tried-in-experiments). Volumes belong in the cluster, not in the base, because here any machine may go.
