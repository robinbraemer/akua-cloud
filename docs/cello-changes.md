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

**On a single machine**

- A cloud of its own with a file as bucket (`file://…`), which survives a power cut on a Mac.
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
