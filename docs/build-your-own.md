# Build your own ...

Big cloud products look like magic from outside. We think most of them are a mix of the same three patterns. Here are fourteen ideas, how each could be built on a cloud of your own, and what is hard about it.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/build-your-own-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/build-your-own-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/build-your-own-dark.svg">
  <img width="100%" src="images/build-your-own.svg" alt="Build your own. Fourteen ideas in three groups. The parts run today, but we have not built these yet: Google Docs, Shopify, Zapier. The core already ran in an experiment: GitHub, Kubernetes service, Tailscale. Dashed, because a part is still coming: boat.dev, Lovable, AI at home, Neon, Okta, Autoscaling, A till, Cloudflare.">
</picture>
</p>

**None of these is a finished product, and we do not offer them.** They are plans, and some are further along than others:

- **The parts run today:** everything it needs works in akua. We have not built the app.
- <img src="images/tried.svg" alt="tried" height="18" align="absmiddle"> The core ran in [an experiment](status.md#tried-in-experiments), but it is not in akua.
- <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> A part that it needs is [planned](status.md#roadmap).

Two things are missing for all of them: apps cannot be reached from the internet yet, and there is no safe place for passwords and API keys.

## Three patterns

If you know these three, you can add the next idea yourself.

### 1. One thing, one object

Every document, every shop, every game gets an object of its own: a small program with its own database, called a [Durable Object](https://developers.cloudflare.com/durable-objects/). It lives on one machine at a time and does its work in order. So your code needs no locks, and there is no big database server for everybody. It sleeps when there is nothing to do.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/one-each-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/one-each-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/one-each-dark.svg">
  <img width="100%" src="images/one-each.svg" alt="One thing, one object. Three shops, each with a program and a database of its own. Two of them sleep, because nobody needs them now. When a machine dies, its objects go on at another one.">
</picture>
</p>

### 2. Head and hands

An object is the head. It knows what should run, and for whom. The hands are normal programs on your machines: a virtual machine, Postgres, an AI model. The head starts them and checks on them. If one is gone, it starts another.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/head-and-hands-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/head-and-hands-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/head-and-hands-dark.svg">
  <img width="100%" src="images/head-and-hands.svg" alt="Head and hands. The head is an object that knows what should run. The hands are programs on the machines, here a virtual machine. If a machine dies, the head starts the hand again on another one. The hands are dashed, because the part that starts them is still coming.">
</picture>
</p>

<img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> The part that lets an app start programs on your machines. We call it `HOSTS` for now. Five of the ideas below wait for it.

### 3. Trigger, steps, a yes

A push, a time of day or a message wakes a [Workflow](https://developers.cloudflare.com/workflows/). It remembers every finished step, so after a crash it goes on where it was. And it can wait until a person says yes.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/step-by-step-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/step-by-step-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/step-by-step-dark.svg">
  <img width="100%" src="images/step-by-step.svg" alt="Trigger, steps, a yes. A message comes in and wakes a workflow. It remembers every finished step, so it goes on at the right place after a crash. Then it waits until a person says yes, even if the program is killed in the meantime.">
</picture>
</p>

## The parts run today

We have not built these three. You could begin now.

### Google Docs or Figma

Everybody in the document sees every change at once.

- **How:** One object per document. All who have it open are connected to the same object. It puts the changes in order, stores them, and passes them on.
- **Uses:** Durable Objects, and WebSockets that stay open while the object sleeps. Pattern 1.
- **Hard:** Two people typing in the same sentence. There are libraries for this, for example [Yjs](https://docs.yjs.dev). We have not tried it here.

Here is the core of it, a document with twenty lines. Put it into a folder as `index.js`:

```js
import { DurableObject } from "cloudflare:workers";

// One object per document. Everybody who has it open is connected to this one.
export class Document extends DurableObject {
  fetch() {
    const { 0: browser, 1: here } = new WebSocketPair();
    this.ctx.acceptWebSocket(here);
    for (const line of this.ctx.storage.kv.list()) here.send(JSON.stringify(line));
    return new Response(null, { status: 101, webSocket: browser });
  }
  webSocketMessage(sender, message) {
    const [line, text] = JSON.parse(message);
    this.ctx.storage.kv.put(line, text);
    for (const other of this.ctx.getWebSockets()) if (other !== sender) other.send(message);
  }
}

export default {
  fetch(request, env) {
    const document = env.DOCUMENT.getByName(new URL(request.url).pathname);
    if (request.headers.get("Upgrade") === "websocket") return document.fetch(request);
    return new Response(page, { headers: { "Content-Type": "text/html" } });
  },
};

const page = `<!doctype html><title>Document</title>
<style>input { display: block; width: 100% }</style>
${"<input>".repeat(20)}
<script>
  const lines = [...document.querySelectorAll("input")];
  let object;
  (function connect() {
    object = new WebSocket(location.href.replace("http", "ws"));
    object.onmessage = ({ data }) => {
      const [line, text] = JSON.parse(data);
      lines[line].value = text;
    };
    object.onclose = () => setTimeout(connect, 500);
  })();
  lines.forEach((input, line) => {
    input.oninput = () => object.send(JSON.stringify([String(line), input.value]));
  });
</script>`;
```

and this next to it as `wrangler.jsonc`:

```jsonc
{
  "name": "document",
  "main": "index.js",
  "compatibility_date": "2026-01-01",
  "durable_objects": { "bindings": [{ "name": "DOCUMENT", "class_name": "Document" }] },
  "migrations": [{ "tag": "v1", "new_sqlite_classes": ["Document"] }]
}
```

Deploy the folder, and open `http://document.localhost:4400/party` in two windows. Every other address is a document of its own. We tried it on a Mac with two browser windows, and killed the program in between: about two seconds later both windows went on, with all lines there. If two people change the same line, the last one wins, and what you type in those two seconds can get lost.

### Shopify

Every shop has a database of its own. A rush at one hardly slows down the others.

- **How:** One object per shop. A new customer is a new name, nothing else. Orders go through a queue to the warehouse and to shipping.
- **Uses:** Durable Objects, Queues, R2 for the pictures. Pattern 1.
- **Hard:** Numbers across all shops need a place where they are collected. And when the tables change, every database has to change on its own.

### Zapier or Temporal

"When an invoice comes in, read it, ask the boss, then pay it." After a crash it goes on at the right step.

- **How:** One Workflow per task, made of steps. `step.waitForEvent` waits for the yes.
- **Uses:** Workflows, Cron, Queues. Pattern 3. In our experiments one waited for its yes across a `kill -9`, and another went on at the right step after one.
- **Hard:** Never doing a thing twice. If the power goes in the middle of a payment, the step runs again. So every step that reaches the outside needs a fixed number of its own, by which the other side can tell that it already knows it.

## The core already ran

<img src="images/tried.svg" alt="tried" height="18" align="absmiddle"> All three ran in experiments, and none of them with akua. [What exactly ran, and what it does not show](status.md#tried-in-experiments).

### GitHub and Vercel

You push. The tests run, every branch gets its own preview, and a yes brings it live.

- **How:** The push wakes an app. A Workflow tests the code and asks you. The code under test runs as a Dynamic Worker, without network and without any rights.
- **Uses:** Git storage (`artifacts`), Workflows, Dynamic Workers. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> An interface through which an app may deploy other apps. Pattern 3.
- **Hard:** Everything that is not JavaScript. `cargo` or `docker build` need containers or virtual machines.

These two ran in the experiment:

```js
import { WorkflowEntrypoint } from "cloudflare:workers";

// Runs whenever someone pushes code.
export class Push extends WorkflowEntrypoint {
  async run({ payload: { app, branch, commit } }, step) {
    const version = await step.do("build and test", () => this.env.BUILDER.build(app, commit));
    await step.do("ship", async () => {
      if (branch === "main") await this.env.DEPLOY.create({ id: version, params: { app, version } });
      else await this.env.CLOUD.deploy(`${app}-${branch}`, version);
    });
  }
}

// Runs when the main branch has a new version.
export class Deploy extends WorkflowEntrypoint {
  async run({ payload: { app, version } }, step) {
    await step.do("preview", () => this.env.CLOUD.deploy(`${app}-preview`, version));
    await step.waitForEvent("your yes", { type: "yes", timeout: "7 days" });
    await step.do("go live", () => this.env.CLOUD.deploy(app, version));
  }
}
```

Around them stood about forty more lines. `BUILDER` fetched the code and ran its test. `CLOUD` was a stand-in that remembered what is live and served it. akua has no such `CLOUD` yet, and it does not tell an app about a push.

### A Kubernetes service, like EKS or GKE

One call, one cluster. Later it could sleep while nobody needs it.

- **How:** One object per cluster. It holds the whole state, for which you would normally run etcd. Kubernetes itself runs unchanged, in containers next to it.
- **Uses:** Durable Objects. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> Containers. Patterns 1 and 2.
- **Hard:** Disks for the pods. And we have only tried it on one server.

### Tailscale

Laptop, server and office in one private network, with names instead of addresses.

- **How:** One object per network, with its members, addresses and names. The machines follow it. The data goes directly between them, never through the object.
- **Uses:** [WireGuard](https://www.wireguard.com). <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> `HOSTS`. Pattern 2. In our experiment a script did the part of the object.
- **Hard:** Machines behind a router that lets nothing in. WireGuard alone does not get through there. [iroh](https://docs.iroh.computer/what-is-iroh), which connects the machines of akua, is made for that.

## A part is still coming

<img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> All eight need something that akua does not have yet.

### boat.dev: a computer for every agent

One call, and shortly after an agent has a Linux computer of its own. It can pause, and its programs go on later where they were.

- **How:** One object per computer: whose it is, where it runs, for how many seconds. It starts the virtual machine with [Firecracker](https://github.com/firecracker-microvm/firecracker). An alarm pauses it when nothing happens.
- **Uses:** <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> `HOSTS`. Pattern 2.
- **Hard:** Code of strangers belongs only on machines that take orders but cannot read the data of the cloud. akua has no such machines yet. Paused computers take a lot of disk. And if the machine dies, everything since the last copy is gone.

A draft of the head. It cannot run yet, and the names may change:

```js
import { DurableObject } from "cloudflare:workers";

// A draft. HOSTS is planned.
// vm-start and vm-pause would be small scripts of yours around Firecracker.
export class Computer extends DurableObject {
  async start(owner, machine) {
    this.ctx.storage.kv.put("computer", { owner, machine });
    await this.run("vm-start");
    await this.used();
  }
  // Called with everything the agent does. After ten quiet minutes the alarm rings.
  used() {
    return this.ctx.storage.setAlarm(Date.now() + 10 * 60 * 1000);
  }
  alarm() {
    return this.run("vm-pause");
  }
  async run(command) {
    const { machine } = this.ctx.storage.kv.get("computer");
    const running = await this.env.HOSTS.get(machine).exec([command, this.ctx.id.toString()]);
    if ((await running.exitCode) !== 0) throw new Error(`${command} failed on ${machine}`);
  }
}
```

### Lovable or v0: one sentence, one app

"Build a holiday planner for our team." A little later it is there, private, with its own data, and everybody can change it with one more sentence.

- **How:** One object per project, with the conversation and the code in Git. An AI model writes the code. It runs at once as a Dynamic Worker, as a preview. A yes turns it into a real app.
- **Uses:** Git storage, Dynamic Workers. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> An interface through which an app may deploy other apps. Patterns 1 and 3.
- **Hard:** The new code may only do what you allow it. And the model comes from a provider, or from the next idea.

### An AI of your own

The computer with the graphics card under the desk becomes the AI for the whole team. No question goes to a provider of AI.

- **How:** A ready-made server for models runs there, such as [vLLM](https://docs.vllm.ai) or [Ollama](https://docs.ollama.com). An app takes the questions, puts them in line, counts who uses how much, and passes them on through iroh. No open port.
- **Uses:** Durable Objects for the line. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> `HOSTS`, also for the connection. Pattern 2.
- **Hard:** One card is soon busy. And if that computer is off, the AI is gone, unless you have a second one.

### Neon: Postgres that sleeps

An app asks for a Postgres and has one. Without questions nothing runs, and a branch of the database for a test takes hardly any space.

- **How:** One object per database is the head. Postgres runs on a machine, but its data lies in the storage of the cloud and not on that disk. If the machine dies, Postgres starts elsewhere with the same data.
- **Uses:** <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> `HOSTS`, and bindings of your own such as `env.POSTGRES`. Pattern 2.
- **Hard:** Never two Postgres on the same data. [Neon's own storage](https://neon.com/docs/introduction/branching) can branch like this, but we have not checked whether it can be run with only a few programs.

### Okta or Cloudflare Access

A door in front of every app: "The team may enter, guests until Friday."

- **How:** An app in the door checks every request, and tells the app behind it who is there.
- **Uses:** The door that akua has. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> A domain of your own, and rules that you write.
- **Hard:** A mistake here lets strangers in. So the door stays shut when that app does not answer.

### Autoscaling, with your own machines

On a normal day everything runs on your own machines. On Black Friday the cloud rents ten servers, and gives them back on Monday.

- **How:** A Cron job looks at the load every minute, orders servers from a provider and adds them, within fixed limits for money and number.
- **Uses:** Cron. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> `HOSTS`, and a way to order servers from code. Patterns 2 and 3.
- **Hard:** It costs money, so it needs a hard limit. And a server may only go back when all its data is somewhere else.

### A till that sells without internet

500 shops with three small computers each. If the internet is gone, a shop goes on selling, and settles with head office afterwards.

- **How:** Every shop is a small cloud of its own. Each sale is stored there first, and a queue sends it on to head office.
- **Uses:** Queues. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> Storage on your own machines, and a view of many clouds.
- **Hard:** The tills have to reach the cloud inside the shop, and there is no plan for that yet. And two shops can sell the same last piece.

### Cloudflare

An agency gives every customer a small cloud. When the customer sleeps, it sleeps too.

- **How:** One object per customer, with limits and the bill, and a cello of its own behind a wall of its own.
- **Uses:** <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> Code of strangers, billing, networks of their own. Patterns 1 and 2.
- **Hard:** Code of strangers is the most dangerous thing on this page. That is why it comes last.

## Better somewhere else

- **Fast everywhere in the world.** That takes hundreds of places. Keep it [at Cloudflare](comparison.md#together-with-cloudflare).
- **Huge reports over all your data, and training AI models.** There, many machines work on one task. That is the opposite of one thing, one object.

## The next one is yours

Take a product you know and ask three questions:

1. **What is the one thing?** A document, a shop, a cluster. It gets an object.
2. **Does it need hands?** A program that is no JavaScript has to run on a machine.
3. **What wakes it, and who has to say yes?** That becomes a Workflow.

Then [start with an app](getting-started.md), or see [which building blocks work](reference/workers.md).

The names on this page belong to their owners. We use them only to say what kind of thing we mean. None of these companies is involved in this project or endorses it.
