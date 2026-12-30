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

These came up when we compared cello with today's [Litestream](https://github.com/benbjohnson/litestream), whose way of copying SQLite it follows, and when we tried what happens if things go wrong. We made them happen in tests, we have not met them in use.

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
- After a late `ctx.abort()`, for example from a timer, the next request gets a fresh object. Before, every request after it failed.

**On a single machine**

- A cloud of its own with a file as bucket (`file://…`). On a Mac, a write counts only once the drive itself has it, so it should survive a power cut. We have not tried a real one.
- cello ends when the program that started it ends, also on a Mac.

**Restarts**

- A returning node takes up its own work without waiting for its old lease.
- A node can ask the others to keep off its objects during a planned restart.

**Containers** (akua does not use them yet)

- Containers of a class can survive a restart of cello.
- Sizes of your own, and more rights for guests in a virtual machine.
- A returning object no longer loses its container to an old timer.

**WebSockets**

- A WebSocket that an object opened elsewhere can be passed on as the response.
