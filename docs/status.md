# Status and roadmap

As of January 1, 2027. Nobody uses akua in production, not even us. This page says what we have tried, what we have not, and what comes next.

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

- **A cloud from before January 1, 2027, does not open with this version.** The data has a new format, and nothing converts it. Your data stays as it is, and the old akua still opens it. [What to do](troubleshooting.md#a-cloud-of-an-older-version)
- **If two machines go down and only one returns, confirmed writes can be missing.** It waits five minutes for the other one, then starts alone, and `akua` says so for a week. In our tests 2 of 9,173 and 245 of 885 were gone. What only the other one had is given up then, even if it returns later. If both return, nothing was missing any more.
- **Restarting a machine in the normal way can lose confirmed writes, with several machines.** If cello stopped an object at its CPU limit, out of memory or through `process.exit()` shortly before, and another machine takes the object over, its last confirmed writes can be missing. In tests of a newer build on a Mac that were up to 76 writes of one object, going back about 2.5 seconds. With this version we did not see it happen in 23 short runs, but the same mistake is in its code. An update with `akua up` restarts cello this way. One machine alone is not affected, and neither is a crash. The fix is being worked on.
- **An object can be closed.** If every copy of a confirmed write that can be reached is damaged, its object does not open. `akua` names it and says what to switch on. If two good copies of the same write differ, you have to decide: [`akua reopen`](reference/commands.md#akua-reopen). This never came up by itself. We forged a copy to see it. If the forged copy is the only one left, cello cannot tell, and takes it.
- **The first writes after an object was stopped can be lost.** If an object sends something out, is stopped right after that with `ctx.abort()` or at its CPU limit, and starts again, its next write can be confirmed before it is safe. If cello dies then, that write is gone. A test that makes up random programs found it, and it came back in 3 of 3 runs on a Mac.
- **Some calls are not taken back when `transactionSync()` fails.** If the code in it throws, `storage.delete()`, `storage.deleteAll()`, `storage.setAlarm()` and `storage.deleteAlarm()` happen anyway. So a key you deleted stays deleted, and after `deleteAll()` everything is gone. No crash is needed for that. We measured it on a Mac, one run for each call. `storage.put()`, `storage.kv.delete()` and SQL are taken back as they should, and in `storage.transaction(async …)` all of them are. So use one of those until the next version. The fix is written and is being reviewed.
- **A `put()` without `await`, and a message right after it.** `storage.put("k", v); ws.send("saved")` sends the message before the write is safe. After a crash the write was gone in 3 of 3 runs on a Mac, with a WebSocket and with a call to another object. Queues send too early as well. Write `await storage.put(…)`, or use `storage.kv.put(…)`. The normal answer to a request waits either way.
- **Two requests and one open `transaction(async …)`.** If a second request to the same object comes back from R2, a TCP connection or `AbortSignal.timeout()` while the transaction of the first is still open, its writes end up in that transaction. If the first one then fails, they are gone too, although the second was confirmed: 7 of 9 runs on a Mac, without any crash. After `fetch()`, KV, D1 and calls to other objects it waits as it should. We know the cause of this one and of the one above, and the fixes are on their way.
- **A value can be visible before it is safe.** If an object writes something after its answer, for example in `waitUntil`, and then falls asleep or gets new code, the next request can already see that value. If the machine and its disk are lost before the value is in the bucket, it is gone again. With storage that stood still, that happened with 20 of 20 objects on a Mac. What was confirmed to the one who wrote it stayed. The fix is written and is being reviewed.
- **A machine that is sick, but not dead, keeps its objects.** While the disk of one machine hung for 30 seconds, requests to objects there waited just as long, in 3 of 3 runs, although the other machine was fine. With its memory full, 28 of 60 failed or took 8 seconds and more. No confirmed write was missing.
- **A machine whose clocks all stood still,** for example a paused virtual machine, can answer with old values for a moment after it wakes up, up to 1.6 seconds in our tests. No confirmed write was missing. In a model it can be, if the other machine loses its disk in the same pause.
- **An endless recursion can stop the machine in rare cases.** Normally the app just gets an error. But if it looks up a name such as `globalThis["URLPattern"]` or `globalThis["CompressionStream"]` for the first time while the stack is almost full, cello stops, and every app on it with it. It starts again by itself. The fix is being worked on.
- **Do not use a resizable `ArrayBuffer`.** SQL stores it as empty, without an error. `crypto.getRandomValues()` and `randomFillSync()` stop the whole machine with it, and every app on it for a moment. Use a normal one, or copy it first: `buffer.slice(0)`. The fix is being worked on.
- **Something you deleted can stay in the bucket.** This happens if an app deletes a facet inside `transactionSync()`. The app does not see it any more, but whoever can read the bucket does.
- Several machines need a bucket at a provider for now. If it is out of reach for more than about five seconds, apps stop until it is back. It is not encrypted.
- There is no backup command, and no way back to an earlier moment.

**Machines**

- One machine alone works on a Mac, several machines on Linux. The two cannot be mixed yet, and data does not move from one to the other.
- `akua invite` does not work for a cloud on a Mac yet, although `akua` suggests it there.
- **A machine that was part of the cloud cannot be shut out again.** [What that means](security.md#known-gaps). There is no command to remove an app either.
- **If all machines get new addresses at the same time, they do not find each other any more.** We only know this from the code. There is no command for it yet. One that moves alone tells the others by itself.
- While a machine is gone, `akua` takes about a second longer to answer.

**Apps**

- Static files need [one line of code](guides/deploy.md#static-files).
- Common lines in a wrangler file, such as `observability`, [stop the deploy](guides/deploy.md#settings-to-take-out-first). No template of Cloudflare works without a change.
- A `build` command in the wrangler file does not find the tools of the project [by itself](guides/deploy.md#a-build-command-of-your-own).
- **An app that uses facets can come to a stop.** Two requests to the same object are enough: one calls another object without waiting for it, the other calls a facet and waits for a timer at the same time. After that no object of the app answers any more, in 5 of 5 runs on a Mac. Nothing stored is lost. Apps without facets are not affected, as far as we know.
- **Stopping an object in the middle of a transaction can lose confirmed writes.** If your code calls `ctx.abort()` inside `transactionSync()` or `transaction(async …)`, or if cello ends it there at its CPU limit, the transaction stays open. Later requests write into it and are confirmed, and if cello dies then, all of them are gone. Measured on a Mac, one run for each case. An error that is thrown is fine: it ends the transaction as it should. So throw inside a transaction, and call `ctx.abort()` only outside of one. The fix is being worked on.
- **An object can stop answering after it was stopped.** If your code calls `ctx.abort()`, or the object hits its CPU limit, while a `transaction(async …)` of another request is still open, for example one that runs on in `waitUntil`, every later request to this object can hang. That happened with 16 of 48 objects on a Mac, and they still hung after five minutes. Other objects are not affected. Restarting cello helped, and everything confirmed was there. The fix is written and is being reviewed.
- **Calls to another object can arrive in a different order.** If you make several calls with the same stub and do not wait for each one, the other object can get them mixed up: in 20 of 20 tests with 20 calls. At Cloudflare they arrive in order. Write `await` before each call if the order matters. A fix for objects on the same machine is being reviewed. Between two machines the order stays open.
- **An app that runs out of memory can stop the whole machine,** and every app on it with it. A loop that keeps filling a list is enough, and so is a request with many megabytes of JSON that the app reads at once. cello starts again by itself. So limit how much an app accepts: look at `Content-Length` before you read a body. The fix is being worked on.
- **A few single calls on huge data stop the machine too.** With many millions of entries or characters, `flat()`, `split("")`, `match()` and a very large `RegExp` made cello stop: 6 of 63 calls we tried, one run each. The JavaScript engine itself gives up there, and Cloudflare's workerd stops in 11 of the same 63. Limiting how much an app accepts helps here as well.
- **Thousands of calls at once, without waiting, can stop the machine.** An object called another one 12,000 to 20,000 times without `await` and was then stopped with `ctx.abort()`: with `fetch`, a test build of cello stopped in 1 of 2 tries. So send many calls in small groups and wait for each group.
- **A facet that was stopped with `facets.abort()` can still send.** Its old request goes on, and its `fetch` and its calls to other objects still go out. At Cloudflare they do not. If `facets.abort()` comes while another call is just opening the facet, the new facet may not see confirmed data, and after a restart it may never open again: 19 of 48 in a test made for this. So wait until the facet has answered before you stop it.
- **A Worker cannot hand a callback to an object.** A function, an `RpcTarget` or a stub as an argument fails with "cannot cross isolate boundaries yet". From object to object it works, as far as we tried it on one machine. Instead, keep a `fetch()` to the object open and send messages both ways over its streams.
- **With several machines, some calls to an object only work if it is on the same machine as the Worker.** Three things fail if it is on another one: a stream as an argument or as a result, a function as a result, and a WebSocket that the Worker opens to the object itself. Your app does not choose the machine, so it can work at first and fail with the second machine. The error is clear, and nothing stored is lost. Plain data works everywhere, and so do `fetch()` with streams in both directions and a visitor's WebSocket that the Worker passes on. We tried it with two cello on one Mac. The fix is being worked on.
- `unhandledrejection` events never arrive. Tools that report errors miss them.
- `txn.rollback()` does not exist. Throw an error in the transaction instead. If your code catches the error of the missing call, everything the transaction wrote stays.
- Secrets cannot be set.
- A sleeping Durable Object gives back its JavaScript, not everything. A little memory and a few open files stay for each one.
- Old states are deleted only by an object that is awake and has written something itself. Those of facets, small extra databases inside an object, are never deleted yet.
- What hangs on `AbortSignal.timeout()` alone does not keep an object awake, `setTimeout()` does. An object that calls `ctx.abort()` in its constructor stays broken until it falls asleep.
- While an app has a WebSocket open to somebody outside, stopping cello takes about half a minute.
- After a planned restart, the first write to an object uploads its database again in full.
- After a hard crash, a Durable Object that waits for an alarm may wake up late. If nothing else calls it, that took more than 150 seconds in our tests. The alarm is not lost.
- D1, KV and queues move with every deploy, which can repeat or interrupt a running query.
- An app has to be deployed after the services it binds to.
- Functions of a service can take and return plain data, but no streams, functions or objects with methods yet.

The program speaks German. Its messages and some comments in the code still have to be translated.

## Measurements

All on one Mac, so they compare things with each other and say little about machines in a data center. "Runs" says how often we repeated it.

**Which version?** The code here is from January 1. It differs from that of December 31 in one thing: what counts as already saved. Its automatic tests pass, except for those that need several machines: they have not run again. The machines in this table ran older versions. Where it matters, the row names the day. Rows without one are from December 30 or before.

| Question | Result | Setup | Runs |
| --- | --- | --- | --- |
| How long does the first build take? | 6 min 38 s, almost 3 GB of disk | Busy Mac with 12 cores, `JOBS=2` | 1 |
| How long from `akua up` to the first page? | 1.1 and 2.3 s | Mac, `akua` already built, sample app, nothing running before | 2 |
| How long until a first Linux machine and its app are online? | 1.0 s | Linux machine in OrbStack, bucket next door, `akua` already there | 1 |
| Do confirmed writes survive if both machines die at once? | 0 of 12,937 missing. Before the fix: 1,097 of 7,353 | Two machines, both off for 30 s, back at once, 4 and 15 s apart. December 31 | 3 rounds each |
| The same, and then they cannot reach each other | 0 of 5,215 missing. Before the fix, in a similar test: 277 of 1,359 | the same, with the line between them cut. December 31 | 2, and 1 before |
| The same, and only one returns | It starts alone after 304 s. 2 of 9,173 missing, and `akua` says that something may be | the same. Night to December 31 | 1 |
| Do they survive damaged data on one machine? | 0 of 4,517 missing. Before the fix: 626 of 1,672 | Two machines, eight objects, five of them damaged by hand. December 31 | 3, and 1 before |
| The same, and the other machine has lost its disk | 0 of 3,468 missing. Before the fix: 839 of 1,335 | the same | 3, and 1 before |
| Are deleted facets gone, and new ones with the same name right? | 940 deleted, 3,842 writes confirmed, 0 wrong | Two machines, 72 facets, cello killed in the middle. December 31 | 3 |
| What if the clock of one machine is 3 or 6 s ahead? | nobody takes over too early, no old values, no confirmed write missing. Before the fix: old values in 6 of 8 | Two machines. December 30 | 12, and 8 before |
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

What these numbers do not show: this very version on several machines, operation over a long time, a real power cut, the real 30 days and 15 minutes, many machines, large databases, high load, a bucket far away.
