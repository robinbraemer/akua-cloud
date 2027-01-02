# What we changed in cello

`cello/` is a copy of [ryuzcorp/cello](https://github.com/ryuzcorp/cello) at commit `0f9b2b1` (version 0.8.0) with changes of ours. It is not an official release, and problems you find in it may well be ours. Please do not report them to the authors of cello before you have checked the original.

The rule for every change: behave like Cloudflare, stay small, bring a test. The list of files is in [MODIFICATIONS.md](../cello/MODIFICATIONS.md). Changed source files say so in their first line.

**Several apps side by side, as on Cloudflare**

- A Durable Object class belongs to its script. Two apps may have a class of the same name, and `script_name` reaches the objects of another app.
- Cron runs in every app, not only in the main one.
- A deploy restarts only the objects of apps that changed. Workflows and Cron of others go on.

**Deploys**

- `cello invoke --at` rehearses versions on one node before they count.
- `cello activate --expect` makes versions count only if nobody else changed them in between.
- `POST /reload` names the version of every script, and does nothing if there is nothing new.

**Losses we found and fixed**

We made these happen in tests, we have not met them in use. The first ones came up when we took two machines down together, damaged files by hand, and set clocks wrong:

- **Both machines down at once.** The first one back did not wait for the other, whose disk could hold the newest confirmed writes. In our test 1,097 of 7,353 were gone, although both returned. Now it waits, see "Restarts" below. In the last test 0 of 12,937 were missing.
- **Both back, but without a line between them.** 277 of 1,359 were missing. Now each brings in the copy that it holds for the other one. 0 of 1,200.
- **A damaged copy counted like a good one.** We flipped a bit or deleted a piece on one machine, and 626 of 1,672 confirmed writes were missing, although the other machine had them. Now every copy is checked, on the own disk, at the neighbour and in the bucket, and the first good one counts. 0 of 4,517.
- **A damaged page of a large database** could reach the app as if it were right. Large databases are read page by page, and there the checksum of the whole file does not help. cello now writes one for each page again, at about a millionth of a second each.
- **A facet that is deleted and created again under the same name.** Killed right after the deletion, all 5 old entries were back, and writes to the new facet could be dropped without a word. Now each creation is a new stream of its own. On two machines, killed in the middle of 940 deletions, all 3,842 confirmed writes of the facets were right.
- **A machine that had been stopped for a while** could still confirm a write to an object that had moved on. In a model that loses the write if the other disk goes too. Now nothing is confirmed after the lease is over, not even with an answer from before.
- **A clock that is wrong.** With one clock 3 or 6 seconds ahead, another machine took over too early, and readers got old values in 6 of 8 rounds. The same clock made a healthy machine stop in 3 of 3. Now nobody takes over before it is proven, on the owner's own clock, that the owner has stopped. After that, 0 of 12 and 0 of 4.

- **Something left an object before the write behind it was safe.** cello keeps one number for how far an object has changed. An answer waits until that much is proven to be saved. In three cases the number was too low, and cello took the write for an old one. In 3 of 3 runs each, a write was gone after a crash although it had been confirmed: if an object called another one inside `transaction(async …)`, after `storage.sync()` if only one or two rows had changed, and after `deleteAll()`, where the deleted data came back. Now one single place computes the number, and a test makes up thousands of random orders of writes, transactions and calls and compares it with what is really on the disk. It found the third case by itself.

- **One app could stop the whole machine with an alarm far in the future.** More than about two years ahead was too much for the queue of timers, and cello ended, with every app on it. Stored alarms and Workflows did it again after each start. Now cello waits in steps of a year. An alarm in three years stayed quiet until its time and then rang once, in 3 runs with a clock that we moved. A `setTimeout()` of more than 25 days no longer fires at once either. Both are now as in [workerd](https://github.com/cloudflare/workerd), Cloudflare's own runtime: we gave the same app the same odd numbers in both.

The others came up when we compared cello with today's [Litestream](https://github.com/benbjohnson/litestream), whose way of copying SQLite it follows:

- **Deleting old states took current ones along.** An object starts a new epoch, a folder of its own in the storage, whenever its machine restarts or it moves. With `file://` as bucket, deleting epoch 1 also deleted epochs 10 to 19, because the names begin the same. In our test 396 of 660 confirmed writes were gone. S3 is not affected. The deleting is off in cello unless you ask for it. akua does.
- **An object that had left memory could wake up with an old file** after a crash or a power cut: 74 of 120 writes missing in one test, 132 of 400 in another. A local file now counts only if it was complete, and after a restart only if cello stopped in good order.
- **A clean stop, then a power cut:** the files on the disk could be older than cello believed, and new writes were lost later. The note "stopped in good order" now counts only until the machine boots again (Litestream #1344).
- **A full state could miss writes** when the log on the disk had jumped back. We found it in the code and never reached it in a running cloud (Litestream #1547).
- **A file that is too short** ended the whole process instead of failing one request (Litestream #1431).
- **A queue could stay without its reader** because of an empty entry or some other broken app.

The power cuts were staged: we took away the files that could be missing afterwards. We have not pulled a real plug for this.

**Objects that sleep, and work that is still open**

- cello can let objects fall asleep, but did not look whether they still worked on something. Now a `waitUntil()`, a timer, a `fetch()`, a TCP connection or a call keeps its object awake, each for at most 15 minutes from its start. That is [Cloudflare's rule](https://developers.cloudflare.com/durable-objects/concepts/durable-object-lifecycle/), here for every compatibility date.
- Work in an object no longer ends after 30 seconds. That is the limit of a Worker, not of an object.
- Work that has to end all the same leaves a line in the log of the app.
- One object may have 5,000 answered requests with something still open. Past that it answers 503, so that an app with a leak does not take the memory of its neighbours.
- After a late `ctx.abort()`, for example from a timer, or one in the constructor, the next request gets a fresh object. Before, every request after it failed.

**An object that is stopped in the middle**

An object can be stopped at any moment: by `ctx.abort()`, at its CPU or memory limit, by `process.exit()`, by a new version or a restart. We let a test make up programs and stop them at random, and went through 95 combinations of reason and transaction by hand.

- **An open transaction ends with the request that opened it.** Before, it stayed open. Later requests wrote into it and were confirmed, and after a crash all of that was gone.
- **Nothing of the old object reaches the new one.** Each life of an object in memory has a number of its own. A request with an old number can neither write nor send. The same holds for a facet after `facets.abort()`. Its WebSockets are cut with code 1006, and it gets an error when it asks for its storage, as in workerd. Functions, `RpcTarget`s and streams that it gave away end with it, and so does its hold on its container and on a half-read query. Whoever calls it hears the reason, also from another machine.
- **The object answers again.** Before, a stopped request could keep its place in the line, and everybody behind it waited for good.
- **A failed transaction takes back everything,** also `delete()`, `deleteAll()` and alarms in `transactionSync()`.
- **A `put()` without `await` counts where it stands,** so nothing is sent before it is safe.
- **What comes back from R2, a TCP connection or a timeout** no longer ends up in the open transaction of another request.
- **A restart waits for the last writes of an object that was just stopped.** Before, another machine could take the object over without them. A random test at the core of cello found it after 26 tries. Now it covers two machines, and 201,000 random runs were fine.
- **An answer shows nothing that is not safe yet,** also right after the object slept or got new code.
- **Memory that is full stops the app, not cello.** The same goes for thousands of calls that an app gives up, and for names that are used for the first time while the stack is almost full.
- Opening a facet no longer holds up all objects of an app.
- Calls with the same stub arrive in their order, if the object is on the same machine.
- An app may call itself 32 levels deep. Calls next to each other no longer count.

**One object in trouble does not hold up the others**

- A single damaged or contradictory piece used to hold up every object of the machine that was gone. In one test a whole app stayed away. Now only that one object stays closed, and `GET /recovery` names it with the reason.
- If two good copies of the same write differ, nobody can know which one was confirmed. cello does not guess. The object stays closed on every machine, and all copies stay in the bucket, until somebody decides with `POST /recovery/reopen`. In akua that is [`akua reopen`](reference/commands.md#akua-reopen). We only ever got there by forging a copy.
- An object that cello resets, because the proof for a write did not come in time, uploads its last confirmed writes itself. Before, it needed the disk of the neighbour for that, and without it never opened again.
- Files in the page cache of Linux no longer count as memory in use. Before, 25 of 80 calls got no answer within 8 seconds on a machine that had only read or written large files.

**On a single machine**

- A cloud of its own with a file as bucket (`file://…`). On a Mac, a write counts only once the drive itself has it, so it should survive a power cut. We have not tried a real one.
- cello ends when the program that started it ends, also on a Mac.

**Restarts**

- When all machines were down, the first one back waits for the others before it starts, because the newest confirmed writes may only be on their disks: 20 seconds in cello, 300 with akua (`CELLO_LOG_WITNESS_GRACE_S`). It starts as soon as they answer. If they do not, it starts alone and writes down that something may be missing.
- Time in which the bucket takes nothing does not count for that, because then nobody can show that they are alive.
- A returning node takes up its own work without waiting for its old lease.
- A node can ask the others to keep off its objects during a planned restart.

**The data has format 3**

- A bundle, a file in which cello collects the newest writes of many objects, has a checksum on its table of contents. Before, one flipped bit there could give a write to the wrong object.
- Together with the new streams for facets this changes the format. A cello that finds data of another format stops, says so and leaves the data as it is. There is no conversion. [What that means for you](status.md#known-limits)

**How we check these rules**

- The decisions about who may confirm, who may take over and what may be deleted stand alone, without network, disk or clock. Random tests in `cello/crates/logic/tests` and `cello/crates/ltx/tests` feed them.
- A model runs the same code through every order of events that small cases allow, with crashes and damaged copies in between. It is not in this repository. It is checked itself: we built 53 mistakes into the code, and a test or the model found all but one, which turned out to do no harm.

**Containers** (akua does not use them yet)

- Containers of a class can survive a restart of cello.
- Sizes of your own, and more rights for guests in a virtual machine.
- A returning object no longer loses its container to an old timer.

**WebSockets**

- A WebSocket that an object opened elsewhere can be passed on as the response.
- A Worker can open a WebSocket to an object on another machine and keep it.
- The last message of a Worker arrives, also if the Worker ends right after it, and then exactly one close.
- A WebSocket that nobody accepts ends with its request. Before, each one stayed open for good.
- A deploy cuts the WebSockets taken with `accept()` at once, with code 1012, and the object answers with the new code after about 0.4 seconds. Before, it answered nobody for a minute. What a visitor sends after the cut is dropped. Before, it could end up at the new object, which did not know the sender.
- A deploy no longer waits for somebody who writes without a pause. With a slow bucket that took a minute, now about a second. Messages for WebSockets of the hibernation API wait and reach the new code, in their order.
- A `POST` that becomes a WebSocket works with a large body, also if the object is on another machine.

**Values that arrive as they were sent**

- **Numbers** keep their last digit in D1, in SQL and in `vars`. Before, 75 to 79 of 400 random numbers in D1 came back a tiny bit different. `Infinity` and `-0` stay what they are in the SQL of an object. Every number is bound as `REAL` there, as in workerd, so `1 / 2` is `0.5` and not `0`. [If you store numbers as text](status.md#known-limits), read this first.
- **`vars`** may hold whatever JSON can: numbers, lists and objects, with their keys in the order you wrote them.
- **Names** of objects and methods may have any character, also from another machine.
- **A stream** can go to an object on another machine, and come back from it. It ends once: whole, or with an error, also if one of the two machines dies in the middle. In 240 random runs none was cut short without an error. What an object sends in one goes out only after the writes before it are safe.
- A stream that an object keeps for a later call arrives whole. One that was cleared away, was read before, or is sent twice fails with an error. Before, these looked like an empty stream.

**Odd values no longer stop the machine**

- A selector for `HTMLRewriter` with very many nested `:not(…)`, `URLPattern` after the app has set `Object.prototype.toJSON`, and a text that is too long for `btoa()` are now errors of the app. We called everything an app can reach, 4,253 ways, with odd values to find them.
