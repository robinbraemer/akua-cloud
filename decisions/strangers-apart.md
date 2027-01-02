# Strangers never share a process

**coming**: Decided, and not built yet. This page shows how it will be.

One account, one runtime. Only the owner may loosen that.

## The question

You want to run the code of others: your customers write apps, and they run in your cloud. How far apart do they have to be?

## What we chose

**Everybody gets an account, and every account gets a runtime of its own.** Its own process, its own folder, and a wall around it.

- **Your own apps stay together** in one account. They trust each other, and calls between them are fast.
- **A runtime sleeps** when nobody needs it. So what counts is how many are awake, not how many exist.
- **How strong the wall is, you say.** For your own code a light one. For strangers [gVisor](https://gvisor.dev), or a small virtual machine where the hardware allows it.

"Never two accounts in one process" is the rule. Only the owner will be able to loosen it, with [the finger](https://robinbraemer.github.io/akua-cloud/decisions/finger.md), and only once the runtime is hardened for that.

## Why

JavaScript engines separate programs from each other well, and still a gap is found again and again. If two strangers are in the same process, one such gap is enough. With a process for each, whoever breaks out stands in front of the next wall, and finds only their own data.

It is also easy to understand. An account is there, so its runtime is there. We had a cleverer plan, in which apps were grouped and moved by themselves. It had gaps in exactly the places that nobody could explain any more, and we threw it away.

## What others do

- **Cloudflare** does put many customers [into one process](https://developers.cloudflare.com/workers/reference/security-model/). They group them by trust, and have built many more walls around it. With millions of customers it would not work any other way.
- **[workerd](https://github.com/cloudflare/workerd)**, the same runtime for everybody, says of itself that it is not a hardened sandbox. The one [inside akua](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#known-gaps) says the same. We believe both.

## What we give up

- **Memory.** Each account that is awake needs about 25 MB on each machine, with a strong wall about 50 MB. With a thousand awake at once that is a lot.
- **The first request after a pause waits,** 0.1 to 0.4 seconds in our tests, with the storage nearby. When ten woke at once, it was about one second.
- **Moving an app to another account** will mean a short break, because its data moves too.

## Where it stands

Accounts do not exist yet. Today all apps of a cloud share one process, so [never run the code of strangers](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#known-gaps). [tried] We measured the walls, the sleeping and the waking up one by one.

## What would change our mind

Very many small customers who are awake all the time. For them Cloudflare's way is cheaper. It would be possible here too, because the data belongs to the account and not to the process. But first the runtime would have to be hardened for it.
