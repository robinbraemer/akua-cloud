# One look tells you everything

You type one word. You see what runs, whether a machine may fail right now, and what to do next.

The word is `akua`. There is no dashboard to learn and no list of green lights to interpret. These are five days in the life of one cloud. Your agent gets the same answer, in a form that it can read.

### The first day: There is nothing yet

```console
$ akua
No cloud yet.

To do:
  Start on this computer, without an account:
    akua up
```

Your agent reads (akua --json):

`"state": "no-cloud"`

### One machine: It runs, and it says what is missing

```console
$ akua
Everything is running. If server fails, the app stops until it is back.

  App      shop
  Machine  server  running

To do:
  Add a second machine, so that one may fail.
    akua invite
```

Your agent reads (akua --json):

`"state": "app-running"`

`"may_lose_a_server": false`

### Two machines: Nothing to do

```console
$ akua
Everything is running. One machine may fail.

  App      shop
  Machine  mini-pc  running
           server   running
```

When there is nothing to do, it does not invent anything.

Your agent reads (akua --json):

`"may_lose_a_server": true`

`"todo": []`

### A bad day: One is gone

```console
$ akua
One machine is gone. The app goes on. If server fails too, the app stops until it is back.

  App      shop
  Machine  mini-pc  gone for 3 min
           server   running

To do:
  Switch mini-pc on again. The rest happens by itself.
  Or add a new machine.
    akua invite
```

Your agent reads (akua --json):

`"state": "gone"`

`"gone_seconds": 180`

### A worse day: Both were off

One of them is back. It does not simply start, because the other one may have an order that nobody else has.

```console
$ akua
One machine is gone. server waits for mini-pc. Something confirmed may be there that is nowhere else.

To do:
  Switch mini-pc on, then it goes on at once. Otherwise server starts alone in 4 min, and what was confirmed last may be missing.
```

Your agent reads (akua --json):

`"state": "app-starting"`

`"seconds_left": 240`

It works like this today. The program still answers in German, so the English words here are [coming].

## Why so little

Most of the time you have one question: do I have to do something? So the first line answers that, and the last one is a command that you can copy. Everything else would only stand in the way.

It also has to be true. Whether a machine may fail is not a setting that somebody once made. akua asks how the machines are right now.

An agent does not read the text, because the text may change. It takes [the same answer as JSON](https://robinbraemer.github.io/akua-cloud/reference/commands.md#akua).

## Done when

- [x] **The first line says whether one machine may fail.** Tested with one machine, with two, and with one of two gone.
- [x] **Every problem comes with the next step.** In words, and as a command where there is one.
- [x] **Your agent gets the same as you.** akua --json is part of the test.
- [x] **It says so when something may be missing.** Tested with both machines off and only one coming back.
- [ ] **Logs, numbers and warnings, when one look is not enough.** Until then you read what your app prints on the machine itself. [coming]

## What this does not show

All of this ran on virtual machines, and only with one or two of them. [What akua cannot know](https://robinbraemer.github.io/akua-cloud/status.md#known-limits) is written down. And on a Mac it suggests `akua invite`, which does not work there yet.

To see it break: [a machine dies, the shop keeps selling](https://robinbraemer.github.io/akua-cloud/stories/a-machine-dies.md).
