# The same code as on Cloudflare

Where our runtime differs, we change the runtime, and not your app.

## The question

We could have made up our own way to write apps, with better names here and there. Why do we take the one of a large company?

## What we chose

**The same names, the same calls, the same behaviour as Cloudflare Workers.** If something behaves differently here, that is our mistake, and we repair it in our runtime.

We add something of our own only where Cloudflare has nothing. Your own machines for example, because there you have none.

## Why

- **You can leave.** In both directions. An app that runs here runs there too, unless it uses something that only one of us has. Nobody locks you in, not even we.
- **It exists already.** The documentation, the examples, the libraries, the tools. None of that has to be written again.
- **Agents know it.** They have read thousands of Workers, and not one line of ours.
- **It has been thought through.** Durable Objects solve the hardest part, and we would not have found a better cut.

## What that has cost us so far

Two apps with a class of the same name got in each other's way, and one app could not use an object of another one. Both work on Cloudflare. A way around would have been quick: give the classes other names while uploading. We changed the runtime instead. [All our changes](https://robinbraemer.github.io/akua-cloud/reference/cello-changes.md)

## What others do

- **[workerd](https://github.com/cloudflare/workerd)** is Cloudflare's own runtime, and its code is open. It can also run on several machines with a bucket. In October the makers of a similar runtime [joined Cloudflare](https://blog.cloudflare.com/deno-joins-cloudflare/) to make running it yourself easier. So this way of writing apps does not depend on us.
- **[WinterTC](https://wintertc.org/)** works on a small set of calls that all such runtimes have in common. It is useful, but it does not include objects with a database, and those are the point here.

## What we give up

- **We run behind.** Cloudflare adds new things all the time. What we do not know yet [stops the deploy](https://robinbraemer.github.io/akua-cloud/reference/workers.md) and says so, instead of failing quietly.
- **Some things look strange here.** An option that says on which continent an object should live means nothing in your office.
- **We cannot repair a name we do not like.**

## What would change our mind

If the calls began to make sense only in Cloudflare's own network. Then we would keep the ones we have, and stop following.
