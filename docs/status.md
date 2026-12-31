# Status and roadmap

As of December 31, 2026. Nobody uses akua in production, not even us. This page says what we have tried, what we have not, and what comes next.

## What works

Each point but the last two has an automatic test that uses akua the way a person would.

| | Tested on |
| --- | --- |
| A whole cloud on one machine, without an account | Mac with Apple silicon |
| Bring an app online, replace it while people use it | Linux, Mac |
| Add a machine with an invitation | Linux |
| Lose a machine without losing a confirmed write | Linux |
| See what is running and what to do next, as text and JSON | Linux, Mac |
| Many apps side by side, staging, `script_name`, WebSockets, Cron in every app | Linux |
| A service that apps use through a binding: [`examples/database`](../examples/database) and [`examples/orders`](../examples/orders) | Mac, by hand |
| Most features of Cloudflare Workers: [the list](reference/workers.md) | Mac, by hand, a few calls each |

"Linux" means three ARM machines in OrbStack on one Mac, with a small S3 server on a fourth. Machines in a data center, a real storage provider, x86-64 and Intel Macs have not been tried.

## Tried in experiments

These things ran, but they are not in akua. The code of the experiments is not in this repository. They were small, and they show that something can be done, not that it is done. How they could become apps of your own: [Build your own ...](build-your-own.md).

| | What ran | Runs | What it does not show |
| --- | --- | --- | --- |
| **An app that handles new versions** | It noted a preview, waited for a yes, and only then noted the new version as live. We killed it with `kill -9` while it was waiting, and it went on waiting | 2 | Preview and switch to live were a stand-in that only took notes. One Mac. Nobody checked who gave the yes |
| **Your own GitHub** | We pushed with the normal `git`. An app tested the code, made a preview for each branch, and listed them on a page of its own. `main` went live after a yes. If a test failed, nothing came out | 3 | A stand-in served the previews and the live app. One Mac, small projects, no containers |
| **Kubernetes, as an app** | A whole Kubernetes 1.38 as one Worker on cello 0.8, with the state of each cluster in a Durable Object. 465 of the 467 official conformance tests passed. We killed cello and deleted the container and its local data on that server. The same pod ran again 12 to 26 seconds later, and a later version with a safeguard took longer | 1 of each test | The two that failed need a second machine in the cluster. This is no official certificate. One rented server, and not with akua. cello still needs changes for it, which our test code imitated. Sleeping when nobody needs it: we only measured parts of that |
| **Private networks** | Two networks with the same addresses and names across two Linux machines. Neither saw the other, and a removed one was gone at once | 2 | Set up by a script as root, not by an app. No firewall inside a network. Virtual machines |
| **Moving a small cloud** | Stopped on one Linux machine, copied, started on another. 200 of 200 entries were there, and it went on writing | 3 | From a Mac to Linux. While it is running. Large data |

## Roadmap

| When | What |
| --- | --- |
| **Next** | **Storage on your own machines.** They keep all data and agree among themselves. R2 or S3 become a copy that you may have, always encrypted. **Taking a machine out** with `akua host remove`: it hands over what it holds, and has no access any more. **Growing from any machine**, also from the Mac you started on. |
| **Before real use** | Dangerous steps only with your fingerprint, and a second way on paper. Remove an app. Secrets. Rebuild everything from a copy, and go back to an earlier moment. Logs, metrics, warnings |
| **What goes on top** | Scripts that run commands on machines and open connections between them. With these: a public entrance with your own domain and rules for who may enter, private networks. The whole cloud described in one file. Your own rules for who may deploy. Propose and approve versions |
| **Containers** | For everything that cannot be a script, such as Postgres or Kubernetes. An object starts its container next to itself on the same machine, and looks after it. No script has to run commands on the machine for that |
| **Apps that manage the cloud** | How a new version goes live, who may do what, when a server is added. The code of an app in a Git repository next to it, and an app that reacts to a push. Servers that such an app orders and gives back |
| **By itself** | Updates that nobody notices. A replacement for a lost machine, after you said yes. Machines at home without an open port |
| **For others** | Code of strangers behind a wall of its own. Clouds that sleep as a whole and wake up for a request. Your software in the cloud of a customer, who says yes to each version |
| **Only an idea so far** | Playing an error of yesterday again, with the code and the data of that moment |

An order, not a promise. There are no dates.

**On purpose not:** volumes in the base, and sending a percentage of traffic to a new version. Both can be built on top.

## Known limits

**Data**

- **If two machines go down together, confirmed writes can be missing, even if both return.** In our test 1,097 of 7,353 were gone after both had been off for 30 seconds, and `akua` said that all was well. The same can happen if both restart and cannot reach each other. In development nothing is missing any more when both return (0 of 4,963, one run). If only one returns, writes can still be missing there, but `akua` says so.
- **If data on the disk of one machine gets damaged, confirmed writes can be missing, even though the other machine has them.** We caused it on purpose: on one of two machines we flipped a bit in the newest data of some objects, or deleted a piece of it, before it had reached the bucket, and had the objects opened again. 626 of 1,672 confirmed writes were missing, three objects could not be read, and `akua` said that all was well. This was a cello slightly newer than the one here. We have not measured this version, but it does not have the fix either, so expect the same. In development 0 of 4,517 were missing, in three runs.
- **A Durable Object facet that an app deletes and creates again under the same name can lose writes without a word.** Seen in one test of a slightly newer cello, with an old facet that had already been saved to the bucket. A new name each time should avoid it, but we have not tried that.
- **The clocks of all machines must be right.** With one clock 3 or 6 seconds ahead, readers got old values for a moment in 6 of 8 runs. No confirmed write was missing. This too was a slightly newer cello.
- **A machine that was frozen for a while,** for example a paused virtual machine, can confirm a write to an object that has moved on in the meantime. If the other machine also loses its disk then, the write is gone. It can also answer with old values for a moment after it wakes up. The first is fixed in development, the second is not.
- **None of these fixes is in this version yet.** When we switched off one machine and the data on the other was sound, no confirmed write was missing.
- Several machines need a bucket at a provider for now. If it is out of reach for more than about five seconds, apps stop until it is back. It is not encrypted.
- There is no backup command, and no way back to an earlier moment.

**Machines**

- One machine alone works on a Mac, several machines on Linux. The two cannot be mixed yet, and data does not move from one to the other.
- `akua invite` does not work for a cloud on a Mac yet, although `akua` suggests it there.
- **A machine that was part of the cloud cannot be shut out again.** [What that means](security.md#known-gaps). There is no command to remove an app either.
- `akua` can still say for up to three seconds that a machine may fail when one has just gone.

**Apps**

- Static files need [one line of code](guides/deploy.md#static-files).
- Common lines in a wrangler file, such as `observability`, [stop the deploy](guides/deploy.md#settings-to-take-out-first). No template of Cloudflare works without a change.
- A `build` command in the wrangler file does not find the tools of the project [by itself](guides/deploy.md#a-build-command-of-your-own).
- Secrets cannot be set.
- A sleeping Durable Object gives back its JavaScript, not everything. A little memory and a few open files stay for each one.
- Old states are deleted only by an object that is awake and has written something itself. Those of facets, small extra databases inside an object, are never deleted yet.
- What hangs on `AbortSignal.timeout()` alone does not keep an object awake, `setTimeout()` does. An object that calls `ctx.abort()` in its constructor stays broken until it falls asleep.
- While an app has a WebSocket open to somebody outside, stopping cello takes about half a minute.
- After a planned restart, the first write to an object uploads its database again in full.
- After a hard crash, a Durable Object that waits for an alarm may wake up late.
- D1, KV and queues move with every deploy, which can repeat or interrupt a running query.
- An app has to be deployed after the services it binds to.
- Functions of a service can take and return plain data, but no streams, functions or objects with methods yet.

The program speaks German. Its messages and some comments in the code still have to be translated.

## Measurements

All on one Mac, so they compare things with each other and say little about machines in a data center. "Runs" says how often we repeated it.

| Question | Result | Setup | Runs |
| --- | --- | --- | --- |
| How long does the first build take? | 6 min 38 s, almost 3 GB of disk | Busy Mac with 12 cores, `JOBS=2` | 1 |
| How long from `akua up` to the first page? | 1.1 and 2.3 s | Mac, `akua` already built, sample app, nothing running before | 2 |
| How long until a first Linux machine and its app are online? | 1.0 s | Linux machine in OrbStack, bucket next door, `akua` already there | 1 |
| Do confirmed writes survive if both machines die at once? | **No.** 458, 297 and 342 missing, 1,097 of 7,353 together | Two machines, both off for 30 s, back at once, 4 and 15 s apart | 3 |
| Do they survive damaged data on one machine? | **No.** 626 of 1,672 missing. 839 of 1,335 if the other machine had lost its disk too | Two machines, eight objects, five of them damaged by hand. A slightly newer cello | 1 each |
| What if the clock of one machine is 3 or 6 s ahead? | old values for a moment in 6 of 8 runs, no confirmed write missing | Two machines. A slightly newer cello | 8 |
| Do confirmed writes survive one dead machine? | 4,563 orders confirmed, 0 missing, longest pause 6.2 s | Two machines. Orders without a pause, then network off, processes killed, virtual machine stopped | 1 |
| The same with the changes of December 29 | 5,329 confirmed, 0 missing, longest pause 6.1 s | the same. What we changed about open work the night after is not in it | 1 |
| The same with an earlier version | 3,771 confirmed, 0 missing, longest pause 6.0 s | the same | 1 |
| Do visitors notice deploys of other apps and broken deploys? | 6,028 and 488 pages in two tests, 0 errors | One and two machines, page loaded over and over | 1 each |
| What does one write cost on a Mac? | median 5.7 to 5.9 ms, longest 68 ms | 100 orders, one after another, written through to the drive | 3 |
| What happens when the disk is full? | nothing confirmed while full, back 1 s after space is freed, 20 of 20 orders there | Mac, 260 MB disk image | 1 |
| What if the bucket is away for 8 s? | cello stops itself, nothing confirmed is missing | cello without akua, one machine, bucket cut off | 2 |
| Does a service keep its data when cello is killed or the service is replaced? | yes, all rows there | Mac, `examples/orders` with `examples/database`, by hand | 1 each |
| How much memory does cello need when idle? | about 40 MB | Linux machine in OrbStack | 2 readings |
| What do sleeping objects save? | 929 MB without sleep, 191, 226 and 272 MB with it | Mac, cello alone, 400 objects that each remember 1 MB | 1, and 3 with it |
| How long does an object need to wake up? | median 1.4 ms, against 0.8 ms awake | Mac, cello alone, small objects | 1 |
| Does deleting old states take anything that counts? | 0 confirmed writes missing, also with `kill -9` in the middle | Mac, cello alone, 10 objects that change their owner again and again, with a deadline of seconds instead of 30 days | 6 |

What these numbers do not show: operation over a long time, a real power cut, the real 30 days and 15 minutes, many machines, large databases, high load, a bucket far away.
