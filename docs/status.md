# Status and roadmap

As of December 30, 2026. Nobody uses akua in production, not even us. This page says what we have tried, what we have not, and what comes next.

## What works

Each point but the last has an automatic test that uses akua the way a person would.

| | Tested on |
| --- | --- |
| A whole cloud on one machine, without an account | Mac with Apple silicon |
| Bring an app online, replace it while people use it | Linux, Mac |
| Add a machine with an invitation | Linux |
| Lose a machine without losing a confirmed write | Linux |
| See what runs and what is to do, as text and JSON | Linux, Mac |
| Many apps side by side, staging, `script_name`, WebSockets, Cron in every app | Linux |
| A service that apps use through a binding: [`examples/database`](../examples/database) and [`examples/orders`](../examples/orders) | Mac, by hand |

"Linux" means three ARM machines in OrbStack on one Mac, with a small S3 server on a fourth. Machines in a data center, a real storage provider, x86-64 and Intel Macs have not been tried.

## Roadmap

| | |
| --- | --- |
| **Next** | **Storage on your own machines.** They keep all data and agree among themselves. R2 or S3 become a copy that you may have, always encrypted. **Taking a machine out in good order**, so that it hands over what it holds. **Growing from any machine**, also from the Mac you started on. |
| **Before real use** | Dangerous steps only with your fingerprint, and a second way on paper. Remove an app. Rebuild everything from a copy. Logs, metrics, warnings |
| **What goes on top** | Scripts that run commands on machines and open connections between them. With these: a public entrance with your own domain and rules for who may enter, private networks, Postgres on the storage of the cloud, containers, Kubernetes. The whole cloud described in one file. Your own rules for who may deploy. Propose and approve versions |
| **By itself** | Updates that nobody notices. A replacement for a lost machine, after you said yes. Machines at home without an open port |
| **For others** | Code of strangers behind a wall of its own. Clouds that sleep as a whole and wake up for a request |

An order, not a promise. There are no dates.

**On purpose not:** volumes in the base, and sending a percentage of traffic to a new version. Both can be built on top.

## Known limits

- One machine alone works on a Mac, several machines on Linux. The two cannot be mixed yet, and data does not move from one to the other.
- Several machines need a bucket at a provider for now. If it is out of reach for more than about five seconds, apps stop until it is back.
- What lies in this bucket is not encrypted yet.
- If two machines go down at the same moment and only one returns, about the last two seconds of writes can be missing.
- A sleeping Durable Object gives back its JavaScript, not everything. On a Mac we counted about 0.24 MB and 9 open files that stay for each one.
- Old states are deleted only by an object that is awake and has written something itself. Those of facets, small extra databases inside an object, are never deleted yet.
- What hangs on `AbortSignal.timeout()` alone does not keep an object awake, `setTimeout()` does. An object that calls `ctx.abort()` in its constructor stays broken until it falls asleep.
- While an app has a WebSocket open to somebody outside, stopping cello takes up to 27 seconds.
- After a planned restart, the first write to an object uploads its database again in full. With 40 MB we counted 79 MB.
- After a hard crash, a Durable Object that waits for an alarm may wake up as much as 60 seconds late.
- D1, KV and queues move with every deploy, which can repeat or interrupt a running query.
- An app has to be deployed after the services it binds to.
- Functions of a service can return plain data, but no streams, functions or objects with methods yet.
- `akua invite` does not work for a cloud on a Mac yet, although `akua` suggests it there.
- The program speaks German. Its messages and some comments in the code still have to be translated.

## Measurements

All on one Mac, so they compare things with each other and say little about machines in a data center. "Runs" says how often we repeated it.

| Question | Result | Setup | Runs |
| --- | --- | --- | --- |
| How long from `akua up` to the first page? | 1.1 to 2.3 s | Mac, `akua` already built, sample app, nothing running before | 3 |
| How long until a first Linux machine and its app are online? | 1.0 s | Linux machine in OrbStack, bucket next door, `akua` already there | 1 |
| Do confirmed writes survive a dead machine? | 4,563 orders confirmed, 0 missing, longest pause 6.2 s | Two machines. Orders without a pause, then network off, processes killed, machine off | 1 |
| The same with the changes of December 29 | 5,329 confirmed, 0 missing, longest pause 6.1 s | the same. What we changed about open work the night after is not in it | 1 |
| The same with an earlier version | 3,771 confirmed, 0 missing, longest pause 6.0 s | the same | 1 |
| Do visitors notice deploys of other apps and broken deploys? | 6,028 and 488 pages in two tests, 0 errors | One and two machines, page loaded over and over | 1 each |
| How long does cello need to return after `kill -9`? | 1.1 and 1.5 s | Mac, all confirmed data there | 2 |
| What does one write cost on a Mac? | median 5.7 to 5.9 ms, longest 68 ms | 100 orders, one after another, written through to the drive | 3 |
| What happens when the disk is full? | nothing confirmed while full, back 1 s after space is freed, 20 of 20 orders there | Mac, 260 MB disk image | 2 |
| What if the bucket is away for 8 s? | cello stops itself, nothing confirmed is missing | cello without akua, one machine, bucket cut off | 2 |
| Does a service keep its data when cello is killed or the service is replaced? | yes, both rows there, first answer after 1.0 s | Mac, `examples/orders` with `examples/database`, by hand | 1 each |
| How much memory does cello need when idle? | about 40 MB | Linux machine in OrbStack | 2 readings |
| What do sleeping objects save? | 929 MB without sleep, 191, 226 and 272 MB with it | Mac, cello alone, 400 objects that each remember 1 MB | 1, and 3 with it |
| How long does an object need to wake up? | median 1.4 ms, against 0.8 ms awake | Mac, cello alone, small objects | 1 |
| Does deleting old states take anything that counts? | 0 confirmed writes missing, also with `kill -9` in the middle | Mac, cello alone, 10 objects that change their owner again and again, with a deadline of seconds instead of 30 days | 6 |

What these numbers do not show: long operation, a real power cut, the real 30 days and 15 minutes, many machines, large databases, high load, a bucket far away.
