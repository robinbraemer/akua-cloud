# Rehearse first, then switch

A new version starts once where nobody sees it, and then counts with one single write.

## The question

Some new versions do not even start. When do you want to find out: before it is live, or after?

## What we chose

**First we see it start. Then it counts, everywhere, with one single write.**

> Picture: Upload while the old version runs. Rehearse the new one where nobody sees it. If it starts, one write makes it count on every machine. If not, nothing has changed.

A rehearsal loads the code and calls none of its functions. An app that sends mail when somebody orders does not send any.

## Why

We had it the other way round first: switch, look, and switch back if it goes wrong. It worked in every test we had written. Then somebody read the code only to break it, and asked: what if the machine dies in between?

Then another one finds a version that counts, and cannot know whether anybody has seen it run. It has to guess which one was the last good one. We repaired one case after the other, and every reading found a new one.

With the rehearsal first the question is gone. **What counts has been seen to start. So there is never anything to undo,** no matter who dies when. It also became less code.

## What others do

- **Cloudflare** loads a Worker once while you upload it. If that fails, [it is not deployed](https://developers.cloudflare.com/workers/observability/errors/).
- **[Knative](https://knative.dev/docs/serving/rolling-out-latest-revision/)** moves visitors to a new version once it is ready.
- **Many pipelines** switch, watch for a while, and roll back. This also finds mistakes that show up only with visitors. But it needs somebody who watches, and who survives until the end.

## What we give up

- **It only finds what fails while starting.** A wrong price goes live. For that there is [staging](https://robinbraemer.github.io/akua-cloud/build/staging.md).
- **Two deploys at the same moment wait for each other,** because the second has to rehearse again with the first. [Step by step](https://robinbraemer.github.io/akua-cloud/how-it-works/deploy.md#two-at-the-same-time)
- **It happens on one machine.** If the new version does not start on another one, that machine keeps the old one.

## What would change our mind

Nothing so far. What may come on top is a test of your own between the rehearsal and the write: [your app decides](https://robinbraemer.github.io/akua-cloud/shape/who-may-do-what.md), and it can send the new version a few questions first.
