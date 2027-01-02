# Who may do what

**coming**: Decided, and not built yet. This page shows how it will be.

Two small apps decide it, and you can change both. One says yes or no to every deploy. The other one opens a shell for twenty minutes.

Today only the owner may do anything. That is enough until somebody helps you, for example an agent that repairs your shop at night. It should be able to deploy. But not everything, not always, and not forever.

So rules in akua will be a program and not a list. "Not on Fridays" is one line of code. You get two simple apps to start from, `releases` and `access`, with people, groups and roles in them.

## A deploy is decided every time

Nobody but the owner deploys directly. Everybody else asks the app `releases`, and it decides.

> Picture: Three steps. The agent types akua deploy. Your app releases looks at the calendar and says no, because it is Friday. The shop stays the way it was. All of this is planned.

```js title="releases/index.js" {5-7}
import { WorkerEntrypoint } from "cloudflare:workers";

export default class extends WorkerEntrypoint {
  async deploy(who, version) {
    if (weekday() === "Friday") {
      throw new Error("Not on Fridays. Ask again on Monday");
    }

    await this.env.VERSIONS.goLive(version);
  }
}

const weekday = () =>
  new Date().toLocaleDateString("en", {
    weekday: "long",
    timeZone: "Europe/Berlin",
  });
```

- **`who`** is a key that akua has checked. Nobody can claim to be somebody else.
- **`version`** also says which rights the new version wants. So an agent cannot give the shop more rights in passing.
- **`throw` means no.** Whoever asked gets your sentence as the answer, and everything stays as it is.

Because an app decides, it can also take its time. It can send you a message and wait for your yes, even for days. That is [propose, look, approve](https://robinbraemer.github.io/akua-cloud/status.md#roadmap), and it needs nothing new.

## A shell is decided once, and it ends

It would be no use to ask an app about every key somebody presses. So `access` decides when the shell is opened, and writes one line on the machine:

```js title="access/index.js" {8,10}
import { WorkerEntrypoint } from "cloudflare:workers";

export default class extends WorkerEntrypoint {
  async shell(who, machine) {
    if (who.name !== "agent" || machine !== "mini-pc") {
      throw new Error("Please ask Ana");
    }
    const until = new Date(Date.now() + 20 * 60_000);

    await this.env.MEMBERS.allow({ who: who.key, may: "shell", on: machine, until });
  }
}
```

```console title="What the machine knows now"
WHO     MAY     ON        UNTIL
agent   shell   mini-pc   15:10
```

From then on the machine asks nobody. It reads its line, and at ten past three it closes the shell, even in the middle of a command. The same holds for [a line to a program](https://robinbraemer.github.io/akua-cloud/shape/servers-from-code.md#open-a-line) on a machine.

## Take it back

Delete the line, and akua closes the open shell. There are two things this cannot do:

- **A machine that is cut off does not hear about it.** It goes on until the time in the line is over. That is why the time should be short.
- **A shell is root.** Whoever had one may have left something behind. Twenty minutes are enough for that.

So better give less than a shell. A small app can offer `restart()` and `readLog()`, and [the agent never sees the machine](https://robinbraemer.github.io/akua-cloud/shape/servers-from-code.md#give-others-less).

## What no app can change

Four things lie in the base, so that a broken or a clever rule cannot remove them:

1. **The key of the owner always works,** without asking any app. So you cannot lock yourself out.
2. **Nobody passes on more than they have.** An agent that may deploy the shop can give a helper the shop, and not the cellar.
3. **`releases` replaces neither `access`, nor the door, nor itself.** Otherwise new code would get their rights without anybody saying yes.
4. **New owners, more rights and deleting need your finger.** Your yes sets the frame, and inside it the app decides alone.

## When your rule is broken

Then nobody gets anything new. What was allowed goes on, the shop too, because [visitors never go through these apps](https://robinbraemer.github.io/akua-cloud/decisions/never-wait.md). You repair the rule with your own key.

akua itself never asks an app before it does something. If it did, a broken rule could stop the very repair that it needs.

## What others do

- **Cloudflare** gives out [certificates that live for a short time](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/use-cases/ssh/ssh-infrastructure-access/) for SSH. Their rules are filled in, not written as a program.
- **Google** has a [manager for rights](https://docs.cloud.google.com/iam/docs/pam-overview) that people ask for and that end by themselves, with a yes from somebody else if you want.

Both work with an end date, and so do we. What we do differently: the rule is yours as code, and it runs on your machines.

## Where it stands

Nothing of this is built, and the names in the code are drafts. Today there is exactly one key that may do everything, and [no way to take a machine out again](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#known-gaps). That comes first.

A cloud without these two apps stays possible. It works like today: only the owner may.

How it feels: [my rules, as a program](https://robinbraemer.github.io/akua-cloud/stories/my-rules.md).
