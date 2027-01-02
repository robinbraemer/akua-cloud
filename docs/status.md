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
- **An object can be closed.** If every copy of a confirmed write that can be reached is damaged, its object does not open. `akua` names it and says what to switch on. If two good copies of the same write differ, you have to decide: [`akua reopen`](reference/commands.md#akua-reopen). This never came up by itself. We forged a copy to see it. If the forged copy is the only one left, cello cannot tell, and takes it.
- **A machine that is sick, but not dead, keeps its objects.** While the disk of one machine hung for 30 seconds, requests to objects there waited just as long, in 3 of 3 runs, although the other machine was fine. With its memory full, 28 of 60 failed or took 8 seconds and more. No confirmed write was missing.
- **A machine whose clocks all stood still,** for example a paused virtual machine, can answer with old values for a moment after it wakes up, up to 1.6 seconds in our tests. No confirmed write was missing. In a model it can be, if the other machine loses its disk in the same pause.
- **A few strange values can stop the machine,** and every app on it for a moment: a selector for `HTMLRewriter` with very many nested `:not(…)`, `URLPattern` after the app has set `Object.prototype.toJSON`, and `btoa()` with a text of several hundred MB. So do not pass selectors or patterns of strangers on unchecked. We called everything an app can reach, 4,253 ways, with odd values to find these. The fixes are written and not in this version yet.
- **Long decimal numbers can change in their last digit.** In D1, 75 to 79 of 400 random numbers came back a tiny bit different, for example the 17th digit of a number from `Math.random()`. Half of them were made of random bits, so normal numbers are hit less often. In the SQL of an object only numbers above 2^53 are affected, and there `Infinity` becomes `NULL`. The key-value storage is exact. What is stored already stays as it is. For money, store whole cents. A fix is being worked on.
- **Be careful with a resizable or shared `ArrayBuffer`.** SQL stores it with its bytes now. In a `Response`, a `Blob`, `TextDecoder` and `IdentityTransformStream` it still behaves differently than at Cloudflare. A copy is safe: `buffer.slice(0)`.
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
- **Calls to an object on another machine can arrive in a different order.** If you make several calls with the same stub and do not wait for each one, they got mixed up in 40 of 40 tests with 20 calls. At Cloudflare they arrive in order, and here they do too if the object is on the same machine. Your app does not choose the machine, so write `await` before each call if the order matters.
- **An app that fills its memory is started again.** The request that did it fails, and the objects of this app that share its memory start again with everything they had confirmed. Other apps go on. But one single call ends only when it is done: `JSON.parse` of a 90 MB text took 3.3 GB and 23 seconds first. So look at `Content-Length` before you read a body.
- **A few single calls on huge data stop the machine too.** With many millions of entries or characters, `flat()`, `split("")`, `match()` and a very large `RegExp` made cello stop: 6 of 63 calls we tried, one run each. The JavaScript engine itself gives up there, and Cloudflare's workerd stops in 11 of the same 63. Limiting how much an app accepts helps here as well.
- **A Worker cannot hand a callback to an object.** A function, an `RpcTarget` or a stub as an argument fails with "cannot cross isolate boundaries yet". From object to object it works, as far as we tried it on one machine. Instead, keep a `fetch()` to the object open and send messages both ways over its streams.
- **With several machines, some calls to an object only work if it is on the same machine as the Worker.** Three things fail if it is on another one: a stream as an argument or as a result, a function as a result, and a WebSocket that the Worker opens to the object itself. Your app does not choose the machine, so it can work at first and fail with the second machine. The error is clear, and nothing stored is lost. Plain data works everywhere, and so do `fetch()` with streams in both directions and a visitor's WebSocket that the Worker passes on. We tried it with two cello on one Mac. The fix is being worked on.
- **With several machines, an object with an umlaut in its name cannot be reached from another machine.** The same goes for every name or method with characters outside of plain ASCII, such as `müller` or `größe()`, and for a name with a line break. The call fails with "The Durable Object owner is currently unreachable". Nothing stored is lost, and on the machine that holds the object it works. Until the next version, encode such names, for example with `encodeURIComponent()`.
- **After `ctx.abort()`, an old object can go on at its open WebSocket.** If it took the WebSocket with `accept()`, messages still reach the old object, and it can still write, next to the new one. Cloudflare's workerd cuts the connection with code 1006. We saw it in one run on a Mac. So close your WebSockets before you call `ctx.abort()`. A fix is being worked on.
- **An object cannot keep a function for later.** If it gets a function or an `RpcTarget` from another object, it can call it only until the request that got it is done. After that the call fails with "RPC stub used after being disposed", with `dup()` too. At Cloudflare's workerd it goes on working. So get it again each time you need it. A fix is planned.
- **After `ctx.abort()`, functions that the old object gave away still work.** If a Worker got a function or an `RpcTarget` from the object and calls it afterwards, the old object answers, sends to others, and `storage.kv.put()` in it even writes into the new object. Cloudflare's workerd refuses every such call. We saw it on a Mac, with both on the same machine. So get a new function from the object after an error. A fix is being worked on.
- **A new version waits for open WebSockets.** If an object holds one that it took with `accept()`, it does not answer anybody for up to a minute after a deploy, even if the browser is long gone. At Cloudflare the object keeps answering with the old code for a while, or the deploy cuts the connection, as you choose. Here the next version will cut it at once. A fix is being worked on.
- **The last message of a Worker that ends right away can get lost.** If a Worker opens a WebSocket to an object itself, sends something and is done at once, without closing it or waiting for an answer, the object did not get the message in 1 and 28 of 50 tries, on a busy Mac. At Cloudflare's workerd none was lost. So wait for an answer before the Worker ends. A fix is being worked on.
- **A stream that an object keeps for later is empty then.** If a Worker passes a stream to an object, and the object reads it only in a later call, it gets zero bytes and a clean end, without an error: 50 of 50 on a Mac. At Cloudflare's workerd everything arrives. So start reading the stream in the same call that brings it. A fix is being worked on.
- **A stream that is sent a second time arrives empty.** If a Worker passes the same stream to an object twice, the second one ends at once without an error: 100 of 100 on a Mac. The first one is complete. At Cloudflare's workerd the second call fails, as it should. Use `tee()` if you need a stream twice. A fix is being worked on.
- `unhandledrejection` events never arrive. Tools that report errors miss them.
- **Half of a group of writes can stay if the CPU limit hits in between.** If an object writes several things without an `await` in between, Cloudflare stores all of them or none. Here, with `storage.kv.put()` and `sql.exec()`, what was written before the limit hit stays. Everything inside `transactionSync()` is all or nothing, so use it for writes that belong together. A fix is planned.
- `txn.rollback()` does not exist. Throw an error in the transaction instead. If your code catches the error of the missing call, everything the transaction wrote stays.
- Secrets cannot be set.
- A sleeping Durable Object gives back its JavaScript, not everything. A little memory and a few open files stay for each one.
- Old states are deleted only by an object that is awake and has written something itself. Those of facets, small extra databases inside an object, are never deleted yet.
- What hangs on `AbortSignal.timeout()` alone does not keep an object awake, `setTimeout()` does. An object that calls `ctx.abort()` in its constructor stays broken until it falls asleep.
- While an app has a WebSocket open to somebody outside, stopping cello takes about half a minute.
- If no other machine is there, stopping cello takes 15 seconds as soon as one object was used. With a second machine it took 0.1 seconds. Everything is saved long before that, cello only looks for somebody to take over. A fix is planned.
- After a planned restart, the first write to an object uploads its database again in full.
- After a hard crash, a Durable Object that waits for an alarm may wake up late. If nothing else calls it, that took more than 150 seconds in our tests. The alarm is not lost.
- D1, KV and queues move with every deploy, which can repeat or interrupt a running query.
- An app has to be deployed after the services it binds to.
- Functions of a service can take and return plain data, but no streams, functions or objects with methods yet.

The program speaks German. Its messages and some comments in the code still have to be translated.

## Measurements

All on one Mac, so they compare things with each other and say little about machines in a data center. "Runs" says how often we repeated it.

**Which version?** The code here is from January 1. Since December 31 we changed when something counts as saved, and what happens when an object is stopped. Its automatic tests pass. On one Mac we also ran it with two cello at once. The tests that need several machines have not run again. The machines in this table ran older versions. Where it matters, the row names the day. Rows without one are from December 30 or before.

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
| Does a normal restart lose confirmed writes, right after an object was stopped or got new code? | 0 lost in 120 runs. Before the fix, in a similar test: 10 of 24 runs lost some | One Mac, two cello, one of them is ended while objects are written to, for six reasons to stop. January 1 | 20 per reason |
| Do confirmed writes survive if requests are stopped at a random moment? | 0 lost in 1,080 made-up programs. In an older version, 79 of 320 runs of the worst ones lost some | One Mac, one cello, then `kill -9`. January 1 | 3 |
| Is this version slower? | No clear difference: 74,016 small requests a second (70,321 before), 33,648 reads (36,453), 7,078 and 9,382 confirmed writes in two tests (8,257 and 9,568) | Busy Mac, cello alone. Less than about 15 percent is not visible in this test. January 1 | 3, and 8 for the last one |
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
