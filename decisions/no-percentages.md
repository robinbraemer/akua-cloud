# No rollout by percent

A new version is live everywhere or nowhere.

## The question

Large services do not give a new version to everybody at once. First one percent of the visitors, then ten, then all. If something breaks, few people notice. Why can akua not do that?

## What we chose

**A version counts, or it does not.** There is no state in between, and the base has no function for it.

## Why

- **One write is easy to trust.** All that makes [a deploy](https://robinbraemer.github.io/akua-cloud/how-it-works/deploy.md) safe rests on the fact that there is exactly one moment. With percentages there would be a list of moments, and every one of them could be interrupted.
- **Objects cannot be split.** An object runs in one place, with one version. You cannot give one percent of a shopping cart the new code. What you could split is only the part without data.
- **One percent needs a crowd.** With two hundred visitors a day, one percent is two people. If nothing goes wrong for them, you know nothing.
- **Somebody has to watch.** Without numbers that say "worse than before", a slow rollout is only a slow mistake.

## What others do

- **Cloudflare** has [gradual deployments](https://developers.cloudflare.com/workers/versions-and-deployments/gradual-deployments/). By default each request is assigned on its own, so one visitor can meet both versions while reloading. For Durable Objects they have special rules, because only one version of an object can run at a time.
- **[Google Cloud Run](https://docs.cloud.google.com/run/docs/rollouts-rollbacks-traffic-migration)** and **[Knative](https://knative.dev/docs/serving/rolling-out-latest-revision/)** can split by percent too. Both begin with containers that keep nothing.

This is one of the few places where we leave out something that Cloudflare has.

## What to do instead

- **Look at it first,** as [staging](https://robinbraemer.github.io/akua-cloud/build/staging.md), with data of its own.
- **Switch it on for some people in your code.** One line that asks who is there: `if (user.team === "ours")`. That is better than chance, because you know who sees it, and you can ask them.
- **Go back** by deploying the old code. The [data stays](https://robinbraemer.github.io/akua-cloud/how-it-works/deploy.md#what-a-rehearsal-does-not-see).

## What we give up

A mistake that shows up only with many visitors reaches all of them at once.

## What would change our mind

Somebody with so many visitors that one percent says something. Even then it does not have to be in the base: the door is a script, and a script can pass every hundredth visitor to a second app. You cannot change the door yet, but [that is the plan](https://robinbraemer.github.io/akua-cloud/how-it-works/three-levels.md).
