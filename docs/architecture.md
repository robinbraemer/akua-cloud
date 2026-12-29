# Architecture

Two programs on every machine, one bucket for all of them.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/architecture-dark.svg">
  <img src="images/architecture.svg" alt="Two servers, each running akua and cello, joined with each other and with the laptop by encrypted connections. All permanent data is in one bucket.">
</picture>

| Part | What it does | What it does not do |
| --- | --- | --- |
| **akua** | Keys, connections, invitations, deploys, status. Brings and starts cello | Never runs your code, never decides who owns an object |
| **cello** | Runs Workers and Durable Objects. Decides through the bucket which server owns which object, copies writes | Knows nothing of invitations, keys or the laptop |
| **The door** | A Worker of ours. Finds the app by the name in the address | Has no list to maintain by hand, it is deployed anew when an app joins |
| **The bucket** | Keeps apps, versions, data, and who owns what | Runs nothing |

They are two processes, so that one can restart or crash without the other. On a server, systemd keeps both running. On the Mac, akua looks after cello, and cello ends when akua does.

## A request

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/request-dark.svg">
  <img src="images/request.svg" alt="The way of a request from the browser through akua on the laptop, an encrypted connection, akua on a server, the door and the app to a Durable Object. A write is confirmed once a second server has it on its disk.">
</picture>

1. The browser asks `shop.localhost:4400`. That is `akua open` on your own machine.
2. akua carries the connection to a server through [iroh](https://github.com/n0-computer/iroh): QUIC over UDP, encrypted, both ends proven by their keys. No relay or directory of anybody else is involved, only the addresses your servers told you.
3. The server lets through only the key of the owner.
4. The door finds the app and passes the request on.
5. The app runs right there. If it calls a Durable Object that lives on another server, cello forwards the call.

## A write

A Durable Object lives on exactly one server at a time and has its own SQLite database there. Its answer is held back until its writes are safe:

- **With two or more servers,** when another server has them on its disk. The upload to the bucket runs at the same time.
- **With one server,** when the bucket has them. So each write waits for a round trip to it, which is slower.
- **On the laptop,** when they are on its disk. On a Mac this includes the cache of the drive itself, which costs about 6 ms for each write one after another.

## A failure

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/failure-dark.svg">
  <img src="images/failure.svg" alt="Three moments: both servers run and each write is on two disks. Server 1 loses power. After about six seconds server 2 owns the object, with every confirmed write.">
</picture>

Every server holds a lease in the bucket and keeps renewing it. If it stops, the lease runs out after five seconds, and other servers may take over its objects. Each takeover is counted, and the bucket refuses anything with an older count. So a server that was only cut off, not dead, cannot write to an object that has moved on.

The other server first adds the writes it kept as a copy, then continues. Requests that arrive in between wait.

There is no vote between servers and no leader. The bucket is the only referee, and that is why it must support conditional writes. The price: without the bucket the servers do not dare to continue. See [operations](operations.md#the-bucket).

## A deploy

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/deploy-dark.svg">
  <img src="images/deploy.svg" alt="Pack on the laptop, upload to the bucket, rehearse on one server, then one write makes the version count for all. If it does not start, nothing has changed.">
</picture>

1. The laptop packs the app and sends it to any server.
2. That server uploads it. Nothing refers to it yet.
3. Its cello starts everything as it would run with the new version, and lets the door answer once. No code of your app is called, only loaded, so a rehearsal has no side effects.
4. One conditional write names the new version, and only if nobody else changed the list since the rehearsal. Otherwise it goes back to step 3 with both changes. So no combination of versions ever counts that nobody has seen start.
5. All servers take it. They compare a short fingerprint of what they run every second, so a lost message heals by itself.

Durable Objects of other apps stay where they are, with their memory and WebSockets. D1, KV and queues are still moved with every deploy, which can repeat or interrupt a query that is running.

A rehearsal shows that an app starts. It does not show that it calculates correctly.

## Links between servers

cello talks to its neighbours in plain text and leaves protecting that to the operator. akua does it: every server has an address for each neighbour that exists only inside the machine (`127.…`). What arrives there, akua carries through iroh to the right neighbour. cello believes it is in a quiet private network.

A server is its key, not its address. If its IP changes, it tells the others.

## Ideas we hold on to

1. **Like Cloudflare.** The same code runs here and there. Where cello differs, we change cello.
2. **Only the necessary at the bottom.** akua holds what must be there for a Worker to run. Everything else is a Worker that you can change.
3. **Every server may fail at any time.** So there are no volumes.
4. **Everything is closed until somebody opens it.**
5. **It runs without us.** No account, no call home.
