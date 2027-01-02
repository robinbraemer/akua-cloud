# Free to use, not free to resell

The code is open to read, to change and to run your company on. Only selling the cloud itself is off limits, and that ends after two years.

## The question

You are about to put your apps and your data on akua. So you want to know that nobody can take it away from you, or send you a bill for it one day.

We want to live from it. How do both fit together?

## What we chose

The [Fair Core License](https://github.com/robinbraemer/akua-cloud/blob/main/LICENSE.md), `FCL-1.0-ALv2`. Only that text counts. This is what it means:

| You may | You may not |
| --- | --- |
| Run your company on it, also in production, for free | Sell akua itself, or a cloud that does the same |
| Read it, change it, and pass on your changed version under the same license | Unlock a paid function without its key |
| Build apps on it and sell those | Use our names as if they were yours |
| Ship akua together with your own product, as long as you sell your product and not a cloud | |
| Set it up and look after it for somebody else, for money | |

**Two years after we publish a version, it becomes Apache 2.0.** From then on you may do anything with that version, selling it too. We cannot take that back.

**There are no paid functions today.** Later there may be some that large companies need, unlocked with a key. They become free after two years as well.

The runtime inside, [cello](https://robinbraemer.github.io/akua-cloud/reference/cello-changes.md), is not ours. It stays under Apache 2.0, together with our changes to it.

The name for this is [fair source](https://fair.io). It is not "open source", because that means that everybody may do everything from the first day.

## Why

- **You can stay.** If we stop, or if you no longer like what we do, you have the code and may go on with it.
- **It can only become freer.** A version that is out keeps its license. From strict to free is always possible. The other way would break the trust of everybody who built on it.
- **It is short.** You can read it in five minutes and do not need to count employees or revenue.

## What others do

| | License | What that means |
| --- | --- | --- |
| [workerd](https://github.com/cloudflare/workerd/blob/main/LICENSE), the runtime of Cloudflare | Apache 2.0 | Everybody may do everything. The network around it, which people pay for, is not public |
| [Supabase](https://github.com/supabase/supabase/blob/master/LICENSE) | Apache 2.0 | Everybody may do everything. Money comes from the hosted service, which [can do more](https://supabase.com/docs/guides/self-hosting) |
| [Convex](https://github.com/get-convex/convex-backend/blob/main/LICENSE.md) | Functional Source License | Like ours, but without the paragraph about keys. Apache 2.0 after two years |
| [CockroachDB](https://docs.cockroachlabs.com/docs/stable/licensing-faqs) | its own | Needs a key. Free below 10 million dollars of revenue a year, if it may send usage data |

The first two earn money with a service that runs on their computers. akua runs on yours. Convex was closest. We took the variant that was made for software that people [run themselves](https://fcl.dev).

A limit by revenue would have been possible too. We left it out: you would have to ask a lawyer before you know whether you may start.

## What we give up

- **It is not open source.** Some companies and some Linux distributions will not take it for that reason.
- **Whoever wants to sell the cloud itself needs an agreement with us.** Some good partners will not even ask.
- **After two years everybody has it,** competitors too. We have to be better than our own version from two years ago.
- **We cannot take your code yet.** Before that we need rules for contributions.
