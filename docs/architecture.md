# How it works

Look inside any machine of the cloud and you find the same: two programs and the disk. That is the base. Everything else stands on it as a script.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/inside-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/inside-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/inside-dark.svg">
  <img width="100%" src="images/inside.svg" alt="Every machine is the same inside: cello runs your code, akua connects, guards and starts it, the disk keeps the data, copied. Everything else stands on top as scripts.">
</picture>
</p>

| Part | What it does | What it does not do |
| --- | --- | --- |
| **akua** | Keys, connections, invitations, deploys, status. Brings and starts cello | Never runs your code, never decides who owns an object |
| **cello** | Runs Workers and Durable Objects, decides which machine owns which object, copies writes | Knows nothing of invitations, keys or the machine you type on |
| **Storage** | Keeps apps, versions, data, and who owns what | Runs nothing |
| **Scripts** | Everything else. The first is the door, a Worker of ours that finds the app by the name in the address | Do not depend on one particular machine |

akua and cello are two processes, so that one can restart or crash without the other. On Linux, systemd keeps both running. On a Mac, akua looks after cello, and cello ends when akua does.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/on-top-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/on-top-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/on-top-dark.svg">
  <img width="100%" src="images/on-top.svg" alt="A row of machines is the ground. On it stand your app and a database, drawn solid, because they work today. A private network and Kubernetes are pale: they ran in an experiment. A public entrance and containers have dashed lines, because they are coming.">
</picture>
</p>

## What belongs in the base

Only what must be there before a script can run. Three questions decide it:

1. Does a script need it to start at all? Then it is part of the base.
2. Must it go on when scripts are broken, so that you can repair them? Then it is part of the base.
3. Would somebody want to do it differently? Then it is a script.

Teams, customers, isolation, renting machines, who may enter: all of these are the third kind. The base has no opinion about them.

## Where the data lives

A Durable Object lives on exactly one machine at a time and has its own SQLite database on the disk there. Its answer is held back until its writes are stored:

- **While two or more machines run,** when another one has them on its disk, or when the bucket has them.
- **While only one Linux machine runs,** when the storage outside has them. So each write waits for a round trip. We have not measured what that costs.
- **On a single Mac,** when they are on its disk. This includes the cache of the drive itself, which costs about 6 ms for each write one after another.

**Today** several machines also share a bucket at R2 or S3. Finished files go there, and it is the referee that says which machine owns which object. **Next** the machines do both by themselves, and the bucket turns into a copy you may have. Your apps will not notice the difference.

## A request

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/request-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/request-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/request-dark.svg">
  <img width="100%" src="images/request.svg" alt="Your machine carries the request through an encrypted link. Any machine of the cloud lets in only a key it knows. The door finds the app by its name. The app answers. A write goes to a second machine first, if one is running.">
</picture>
</p>

1. The browser asks `shop.localhost:4400`. That is `akua open` on your own machine.
2. akua carries the connection to a machine of the cloud through [iroh](https://github.com/n0-computer/iroh): QUIC over UDP, encrypted, both ends proven by their keys. No relay or directory of anybody else is involved, only the addresses the machines told you.
3. The machine lets through only the key of the owner.
4. The door finds the app and passes the request on.
5. The app runs right there. If it calls a Durable Object that lives on another machine, cello forwards the call.

## A failure

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/failure-steps-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/failure-steps-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/failure-steps-dark.svg">
  <img width="100%" src="images/failure-steps.svg" alt="While both machines run, a write counts once both have it. One machine drops out and requests wait. About six seconds later the other machine carries on, with everything that counted.">
</picture>
</p>

Every machine holds a lease and keeps renewing it. If it stops, the lease runs out after five seconds, and others may take over its objects. Each takeover is counted, and anything with an older count is refused. This keeps a machine that was only cut off, not dead, from writing to an object that has moved on. The other one does not compare clocks for this. It waits until it is proven that the owner has stopped, on the owner's own clock. One [gap](status.md#known-limits) is known: a machine whose clocks all stood still, such as a paused virtual machine, can answer with old values for a moment.

The other machine first adds the writes it kept as a copy, then continues. Requests that arrive in between wait. Every copy has a checksum, and a damaged one counts like none: the next good one is taken.

**What if all were off?** Then the first one back does not start at once. The newest confirmed writes may only be on the disk of another one, so it waits for that one, up to five minutes. [What you see](troubleshooting.md#after-a-failure)

**Does it still accept writes when only one is left?** Yes. In [our test](status.md#measurements) orders went on after the pause. There is no second machine to hold a copy now, so each write waits until the bucket has it. That should make it slower, but we have not measured by how much. Until the other one is back, nothing else may fail.

**What is where?** With several machines, the bucket holds the code of your apps, their settings, who owns what, and all data except the newest writes. The disk of each machine holds a working copy of the objects that live there, and the newest writes of its neighbour until they have reached the bucket. On a single Mac there is no bucket, and everything is on its disk.

No machine leads. Today the lease and the count are in the bucket, which is why it must support conditional writes. The price: without the bucket the machines do not dare to continue. See [about the bucket](guides/machines.md#about-the-bucket).

## A deploy

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/deploy-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/deploy-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/deploy-dark.svg">
  <img width="100%" src="images/deploy.svg" alt="Upload while the old version runs. Rehearse the new one where nobody sees it. If it starts, one write makes it count on every machine. If not, nothing has changed.">
</picture>
</p>

1. Your machine packs the app and sends it to any machine of the cloud.
2. That one uploads it. Nothing refers to it yet.
3. Its cello starts everything as it would run with the new version, and lets the door answer once. No code of your app is called, only loaded, so a rehearsal has no side effects.
4. One conditional write names the new version, and only if nobody else changed the list since the rehearsal. Otherwise it goes back to step 3 with both changes. So no combination of versions ever counts that nobody has seen start.
5. All machines take it. They compare a short fingerprint of what they run every second, so a lost message heals by itself.

Durable Objects of other apps stay where they are, with their memory and WebSockets. D1, KV and queues are still moved with every deploy, which can repeat or interrupt a query that is running.

A rehearsal shows that an app starts. It does not show that it calculates correctly.

## What goes by itself

You set none of this. The rules come with the program.

- **Objects fall asleep after 2 minutes** in which nobody asks them and nothing is left to do, much as on Cloudflare. What an object only keeps in a variable is gone then, what it stored stays. The next request wakes it. WebSockets with the hibernation API stay open, and alarms ring.
- **An object with open work stays awake:** a `waitUntil()`, a timer, a `fetch()`, a call to somebody else. Each keeps it awake for at most 15 minutes from its own start. For anything longer, or anything that comes back, use an alarm. If work ends because its object had to leave memory, the log says so. A [deploy](status.md#known-limits) does not wait for it either.
- **Old states go after 30 days.** Whenever an object moves or its machine restarts, it begins a new set of files in the storage. The machine that owns the object deletes the old set after 30 days, and only after it has checked that the new one is complete. This keeps the storage from growing without end. It is not an undo: there is no command that goes back to an older state.

## Links between machines

cello talks to its neighbours in plain text and leaves protecting that to the operator. akua does it: every machine has an address for each neighbour that exists only inside itself (`127.…`). What arrives there, akua carries through iroh to the right neighbour. cello believes it is in a quiet private network.

A machine is its key, not its address. If its IP changes, it tells the others.

## Ideas we hold on to

1. **Like Cloudflare.** The same code runs here and there. Where cello differs, we change cello.
2. **Only the necessary at the bottom.** Everything else is a script that you can change.
3. **Any machine may go at any time.** So the base has no volumes.
4. **What nobody needs does not run.**
5. **Everything is closed until somebody opens it.**
6. **It runs without us.** No account, and akua does not call home. [The wrangler of your project does](security.md#where-your-data-is).
