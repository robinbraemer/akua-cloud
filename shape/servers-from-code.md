# Servers from code

**coming**: Decided, and not built yet. This page shows how it will be.

Your app runs a command on one of your machines, the way it would in a container. No SSH, no open port.

There is a computer with a good graphics card under a desk in the office. You want it to answer questions for the whole team, with an open AI model. The model needs Linux and the card, so it cannot be an app. But an app can look after it.

> Picture: An app that works on machines. It lists them, runs a command on one of them, and opens a line to a program there. All of this is planned.

For this an app gets `HOSTS`. That is the name for now.

## Look around

```js
for (const host of await env.HOSTS.list()) {
  console.log(host.name);
}
// mini-pc
// server
// desk
```

The list also says how each machine is reached and how long that takes.

## Run a command

```js
const desk = env.HOSTS.get("desk");
const start = await desk.exec(["systemctl", "enable", "--now", "ollama"]);

if ((await start.exitCode) !== 0) throw new Error("The AI did not start");
```

`exec` is the same call that [Cloudflare has for containers](https://developers.cloudflare.com/containers/api/durable-object-container/#exec), only that the command runs on the machine itself. So what you know from there works here: `cwd`, `env`, `user`, `stdin`, output that arrives while the command is still running, and `kill()`.

- **The command is a list, not a line of text.** A word from outside can never turn into a second command. If you do need a pipe, say so: `["bash", "-lc", "journalctl | tail"]`.
- **It runs as root,** unless you name another `user`.

## Open a line

Ollama listens on the machine under the desk, and nobody else in the network can reach it. Your app can:

```js
const answer = await env.HOSTS.fetch("http://desk:11434/api/generate", {
  method: "POST",
  body: JSON.stringify({ model: "gemma3", prompt: question, stream: false }),
});
```

For anything that does not speak HTTP, a database for example, there is `env.HOSTS.connect("desk:5432")`. The line is encrypted from machine to machine. A program without any app can use one too, and so can your laptop:

```sh
akua connect desk:5432
```

## Give others less

Whoever has `HOSTS` can do anything on every machine. So almost no app should have it. Put a small service in front that offers only what the others need:

```js title="ai.js"
import { WorkerEntrypoint } from "cloudflare:workers";

export default class extends WorkerEntrypoint {
  async ask(question) {
    const answer = await this.env.HOSTS.fetch("http://desk:11434/api/generate", {
      method: "POST",
      body: JSON.stringify({ model: "gemma3", prompt: question, stream: false }),
    });
    return (await answer.json()).response;
  }
}
```

Every other app then says `await env.AI.ask("Which of these invoices is unpaid?")`. It does not know that there is a desk.

In the same way you can offer a database for every app, a place for backups, or [containers the way you want them](https://robinbraemer.github.io/akua-cloud/how-it-works/containers.md#decide-it-yourself).

## When something happens on a machine

You do not have to ask all the time. When a program ends, a file changes or somebody connects, the machine can call your app. Linux already notices these things, through systemd. akua only passes them on.

## What protects you

- **The first time needs your finger.** An app only gets `HOSTS` when the owner says yes. A new version that suddenly wants it waits for that yes too.
- **It runs apart from your other apps,** in a process of its own. Somebody who breaks out of the shop does not land where `HOSTS` is.
- **Everything is written down** on the machine: who, when, which command, and how it ended. What you pass in `env` and `stdin` is not, because that is where passwords belong.

## Good to know

- **The line can break in the middle of a command.** Then you do not know whether it finished. So let Linux keep long work running: write a systemd unit and start that. And make commands that do no harm when they run twice.
- **Is it a service that could run anywhere?** Then take a [container](https://robinbraemer.github.io/akua-cloud/how-it-works/containers.md). `HOSTS` is for the machine itself: its disk, its card, its network.
- **A machine with something special is still one machine.** If the computer under the desk is off, the AI is off, unless there is a second one.

## Where it stands

None of this is in akua yet. Until then you work on your machines the way you always did.

What comes before it: apps will have to be able to pass open lines to each other, which the runtime inside akua refuses today.
