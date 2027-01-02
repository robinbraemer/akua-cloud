# My rules, as a program

**coming**: Decided, and not built yet. This page shows how it will be.

An agent looks after Ana's shop. She decides what it may do, and she does not have to be there when it asks.

### Monday: Two rules

The agent may bring new versions of the shop online, but not on Fridays, because Ana wants a quiet weekend. And it may look at the mini PC when something is wrong, for twenty minutes at a time.

She writes that into two small apps. Changing the rules is a serious step, so akua asks for her finger.

```js title="releases/index.js"
if (weekday() === "Friday") {
  throw new Error("Not on Fridays. Ask again on Monday");
}
```

The agent sees:

I look after: shop

I have a key of my own

### Friday, 14:40: The agent wants to deploy

It has found a mistake in the prices and has a new version ready. Ana sits on the train and notices nothing. She does not have to: her rule is there.

The shop goes on with the version it has.

The agent sees:

`$ akua deploy`

**✗ Not on Fridays. Ask again on Monday**

### 14:50: It wants to look at the machine

The mini PC is slow today. The agent asks for a shell. The app `access` says yes and writes one line on the machine. After that nobody is asked any more.

```console title="mini-pc"
WHO     MAY     UNTIL
agent   shell   15:10
```

The agent sees:

`$ akua shell mini-pc`

Open until 15:10

`# df -h`

### 15:10: The time is over

The machine closes the shell by itself. Nobody had to remember it.

The machine has written down who was there and for how long. The agent tells the rest: the disk was almost full, and it deleted old logs.

The agent sees:

Closed. Your time is over

### Saturday: Ana breaks her own rule

She wants to allow Fridays before Christmas, mistypes, and now `releases` falls over. The shop does not notice. Only new decisions have to wait.

Her own key works without the app. She repairs it from the sofa.

The agent sees (waiting):

No answer. I will ask again later

### Monday, 8:00: Now it may

The same version, the same command, another day.

The agent sees:

`$ akua deploy`

**✓ shop is running**

## Why a program and not a list

A list can say who. It cannot say "not on Fridays", "only when the tests have passed" or "ask me when it is about prices". Every cloud that starts with a list ends up with a language for exceptions. We start with the language that you already have.

And it is yours to read. When somebody asks why the agent was allowed to do that, the answer is twenty lines long.

## Done when

- [ ] **A rule like \u201cnot on Fridays\u201d stops a deploy, and the reason arrives.** [coming]
- [ ] **A shell ends when its time is over, and when you take the right away.** [coming]
- [ ] **With a broken rule, everything that was allowed goes on, and I repair it myself.** [coming]
- [ ] **The app for deploys can replace neither the one for access, nor the door, nor itself.** [coming]
- [ ] **Somebody I have removed does not come back through another machine.** [coming]
- [ ] **Nobody ever has more than somebody gave them.** A test will throw random rights at it and look for a way around. [coming]

## What it will not promise

A shell is root. In twenty minutes the agent can do a lot, also things that stay. If you do not want that, [give it an app with a few functions](https://robinbraemer.github.io/akua-cloud/shape/servers-from-code.md#give-others-less) and no shell. And a machine that is cut off learns only later that you changed your mind.

How to write such rules: [who may do what](https://robinbraemer.github.io/akua-cloud/shape/who-may-do-what.md).
