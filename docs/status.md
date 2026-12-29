# Status and roadmap

As of December 29, 2026. Nobody uses akua in production, including us.

## What works

Each point has an automatic test that uses akua the way a person would.

| | Tested on |
| --- | --- |
| Bring an app online, replace it while people use it | Linux |
| Add a server with an invitation | Linux |
| Lose a server without losing a confirmed write | Linux |
| See what runs and what is to do, as text and JSON | Linux, Mac |
| Many apps side by side, staging, `script_name`, WebSockets, Cron in every app | Linux |
| A whole cloud on a laptop, without an account | Mac with Apple silicon |

"Linux" means three ARM machines in OrbStack on one Mac, with a small S3 server on a fourth. Real servers, a real provider, x86-64 and Intel Macs have not been tried.

## What is missing

| | |
| --- | --- |
| **Next** | Let a cloud grow out of the laptop: add a server, move the data, take the laptop out again. The laptop becomes a machine like any other |
| **Before real use** | Encrypt everything in the bucket. Dangerous steps only with your fingerprint, and a second way on paper. Keep running while the bucket is out of reach. Remove an app, remove a server |
| **For a first real cloud** | Own domain with HTTPS and rules for who may enter. Rebuild everything from a backup. Logs, metrics, warnings. The whole cloud described in one file. Workers that may run commands on servers |
| **After that** | Own building blocks for apps, for example Postgres on object storage. Own rules for who may deploy. Propose and approve versions |
| **Later** | Replace broken servers and update by itself. Servers at home without an open port. Containers. Code of strangers behind a wall of its own |

An order, not a promise. There are no dates.

**On purpose not:** volumes, a consensus system of our own, sending a percentage of traffic to a new version.

## Known limits

- If the bucket is out of reach for more than about five seconds, apps stop until it is back.
- If two servers go down at the same moment and only one returns, about the last two seconds of writes can be missing.
- After a hard crash, a Durable Object that waits for an alarm may wake up as much as 60 seconds late.
- D1, KV and queues move with every deploy, which can repeat or interrupt a running query.
- `akua invite` does not work for a cloud on a Mac yet, although `akua` suggests it there.
- The program speaks German. Its messages and some comments in the code still have to be translated.

## Measurements

All on one Mac, so they compare things with each other and say little about real servers. "Runs" says how often we repeated it.

| Question | Result | Setup | Runs |
| --- | --- | --- | --- |
| How long from `akua up` to the first page? | 1.1 to 2.3 s | Mac, `akua` already built, sample app, nothing running before | 3 |
| How long until a server and its first app are online? | 1.0 s | Linux machine in OrbStack, bucket next door, `akua` already there | 1 |
| Do confirmed writes survive a dead server? | 4,563 orders confirmed, 0 missing, longest pause 6.2 s | Two servers. Orders without a pause, then network off, processes killed, machine off | 1 |
| The same with an earlier version | 3,771 confirmed, 0 missing, longest pause 6.0 s | the same | 1 |
| Do visitors notice deploys of other apps and broken deploys? | 6,028 and 488 pages in two tests, 0 errors | One and two servers, page loaded over and over | 1 each |
| How long does cello need to return after `kill -9`? | 1.1 and 1.5 s | Mac, all confirmed data there | 2 |
| What does one write cost on a Mac? | median 5.7 to 5.9 ms, longest 68 ms | 100 orders, one after another, written through to the drive | 3 |
| What happens when the disk is full? | nothing confirmed while full, back 1 s after space is freed, 20 of 20 orders there | Mac, 260 MB disk image | 2 |
| What if the bucket is away for 8 s? | cello stops itself, nothing confirmed is missing | cello without akua, one machine, bucket cut off | 2 |
| How much memory does cello need when idle? | about 40 MB | Linux machine in OrbStack | 2 readings |

What these numbers do not show: long operation, many servers, large databases, high load, a bucket far away.
