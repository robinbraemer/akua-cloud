# Build your own ...

Big cloud products look like magic from outside. We think most of them are a mix of the same three patterns. Here are fifteen ideas, how each could be built on a cloud of your own, and what is hard about it.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/build-your-own-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/build-your-own-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/build-your-own-dark.svg">
  <img width="100%" src="images/build-your-own.svg" alt="Build your own. Fifteen ideas in three groups. The parts run today, but we have not built these yet: Google Docs, Shopify, Pi or OpenCode, Zapier. The core already ran in an experiment: GitHub, Kubernetes service, Tailscale. Dashed, because a part is still coming: boat.dev, Lovable, AI at home, Neon, Okta, Autoscaling, A till, Cloudflare.">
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

Every document, every shop, every game gets an object of its own: a small program with its own database, called a [Durable Object](https://developers.cloudflare.com/durable-objects/). It lives on one machine at a time and does its work in order. So your code rarely needs locks. Only while it waits for something outside can another request come in between. There is no big database server for everybody, and an object sleeps when there is nothing to do.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/one-each-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/one-each-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/one-each-dark.svg">
  <img width="100%" src="images/one-each.svg" alt="One thing, one object. Three shops, each with a program and a database of its own. Two of them sleep, because nobody needs them now. When a machine dies, its objects go on at another one.">
</picture>
</p>

### 2. Head and hands

The head is an object. It knows what should happen, and it remembers. The hands do the work.

An AI agent shows it best. Its head is a loop: ask the model, use a tool, remember the result. Its hands are the tools, from cheap to expensive: a call to another app, a piece of code in a box of its own, a whole Linux computer. Most work needs only the cheap ones. Those run today.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/head-and-hands-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/head-and-hands-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/head-and-hands-dark.svg">
  <img width="100%" src="images/head-and-hands.svg" alt="Head and hands. One head: the loop of an agent, in an object. Three hands, from cheap to expensive: another app, a piece of code without network, and a Linux computer in a container, only while it is needed. The last one is dashed, because it is still coming.">
</picture>
</p>

<img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> The expensive hand is a container. It is for everything that cannot be a script: `cargo test`, Postgres, a Kubernetes. The object will start it next to itself on the same machine, check it and stop it. Head, container and the API in front will be one script and go live with one deploy. The runtime inside akua [has containers as an experiment](../cello/website/docs/services/containers.mdx), akua does not support them yet.

Two things to know about containers. What one writes to its disk is gone when it stops, so everything that counts belongs in the object or in a bucket. And for a moment two of them can run for one object, when a machine was only cut off. So only the object may decide what counts.

A few ideas change the machines themselves, or need a line to one of them. For these, an app will be able to work on your machines directly. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> We call that part `HOSTS` for now.

### 3. Trigger, steps, a yes

A push, a time of day or a message wakes a [Workflow](https://developers.cloudflare.com/workflows/). It remembers every finished step, so after a crash it goes on where it was. And it can wait until a person says yes. Check who says it. Without a `timeout` of your own the wait ends after 24 hours.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/step-by-step-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/step-by-step-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/step-by-step-dark.svg">
  <img width="100%" src="images/step-by-step.svg" alt="Trigger, steps, a yes. A message comes in and wakes a workflow. It remembers every finished step, so it goes on at the right place after a crash. Then it waits until a person says yes, even if the program is killed in the meantime.">
</picture>
</p>

## The parts run today

We have not built these four. You could begin now, and two of them have a small core here that really runs.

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
  webSocketMessage(_, message) {
    const [line, text] = JSON.parse(message);
    this.ctx.storage.kv.put(line, text);
    for (const everybody of this.ctx.getWebSockets()) everybody.send(message);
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
  let object, sent = []; // what the object has not confirmed yet
  (function connect() {
    object = new WebSocket(location.href.replace("http", "ws"));
    object.onmessage = ({ data }) => {
      const [line, text] = JSON.parse(data);
      if (data === sent[0]) sent.shift();
      if (!sent.some((message) => JSON.parse(message)[0] === line)) lines[line].value = text;
    };
    object.onopen = () => sent.forEach((message) => object.send(message));
    object.onclose = () => setTimeout(connect, 500);
  })();
  lines.forEach((input, line) => {
    input.oninput = () => {
      sent.push(JSON.stringify([String(line), input.value]));
      if (object.readyState === 1) object.send(sent.at(-1));
    };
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

Deploy the folder, and open `http://document.localhost:4400/party` in two windows. Every other address is a document of its own. We tried it on a Mac with two browser windows, and killed the program in between: about two seconds later both windows went on, with all lines there. If two people change the same line, the last one wins. What you type while the program is away is sent when it is back, as long as you keep the window open.

### Shopify

Every shop has a database of its own. A rush at one hardly slows down the others, as long as the machine has room.

- **How:** One object per shop. A new customer is a new name, nothing else. Each order is stored in the shop first. An alarm sends it to the warehouse until the warehouse confirms it.
- **Uses:** Durable Objects with an alarm, R2 for the pictures. Pattern 1.
- **Hard:** The same order can arrive twice, so the warehouse must know its number. When the tables change, every database has to change on its own. And numbers across all shops need a place where they are collected.

### An agent of your own, with Pi or OpenCode

Every person and every project has an agent. It is always there, remembers everything, and uses almost nothing while it does not work.

- **How:** The loop runs in an object, with the whole conversation in its database. You do not have to write it: [Pi Durable](https://earendil.com/posts/pi-durable/) and [OpenCode](https://developers.cloudflare.com/agents/harnesses/opencode/) are made for this. Its cheap hands are other apps and small pieces of code, each in a box of its own. Only when something needs Linux, such as `cargo test`, does the object get a container, and it gives it back afterwards.
- **Uses:** Durable Objects, Dynamic Workers. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> Containers, for the Linux hand. Pattern 2.
- **Hard:** An agent may do whatever its hands may do, so give it few of them, and never a key. If the machine dies in the middle, the model is asked again, and a tool that pays must not run a second time. While it waits for the model, the object stays in memory.

Here is one with Pi Durable, unchanged, and one hand. The model is a stand-in, so it needs no key and nothing leaves your computer. Put it into a folder as `index.js`:

```js
import { DurableObject } from "cloudflare:workers";
import { createModels } from "@earendil-works/pi-ai/models";
import * as faux from "@earendil-works/pi-ai/providers/faux";
import { createRegistry, Harness } from "@earendil-works/pi-durable";
import { obj, str } from "@earendil-works/pi-schema";
import { PiHarness } from "agents/harness/pi";
import { Lifecycle } from "agents/lifecycle";

// The head: Pi's loop, in an object with a memory of its own.
export class Agent extends DurableObject {
  registry = createRegistry();
  harness = new PiHarness({
    defaults: { model: standIn.getModel() },
    harness: ({ storage, context, instrument }) => {
      const models = createModels();
      models.setProvider(standIn.provider);
      this.registry.install({ name: "hands", tools: [runCode(this.env)] });
      return Harness.open(storage, instrument({ models, registry: this.registry }), context);
    },
  });
  lifecycle = Lifecycle.install(this).use(this.harness);

  async ask(question) {
    return (await this.harness.prompt(question)).text;
  }
  async memory() {
    return (await this.harness.session().messages()).flatMap((entry) => entry.model ?? []);
  }
}

// A cheap hand: it runs a piece of code, without network and without any rights.
const runCode = (env) => ({
  name: "run_code",
  description: "Run a JavaScript function and get what it returns.",
  parameters: obj({ code: str() }),
  replay: "safe", // this code can touch nothing, so it may run twice
  async execute({ code }) {
    const box = env.LOADER.load({
      compatibilityDate: "2026-01-01",
      mainModule: "box.js",
      modules: {
        "box.js": `export default { fetch: async () => new Response(await (${code})()) }`,
      },
      globalOutbound: null,
      limits: { cpuMs: 1000 },
    });
    const text = await (await box.getEntrypoint().fetch("http://box/")).text();
    return { output: [{ type: "text", text }] };
  },
});

// The stand-in for the model. It thinks for two seconds and knows only one trick.
const standIn = faux.fauxProvider();
standIn.setResponses(Array(1000).fill(think));
async function think({ messages }) {
  await new Promise((done) => setTimeout(done, 2000));
  const { role, content } = messages.at(-1);
  if (role === "toolResult") return faux.fauxAssistantMessage(`There are ${content[0].text}.`);
  const code = `() => {
    let fridays = 0;
    for (let day = Date.UTC(2027, 0, 1); day < Date.UTC(2028, 0, 1); day += 864e5)
      if (new Date(day).getUTCDay() === 5) fridays++;
    return fridays;
  }`;
  const call = faux.fauxToolCall("run_code", { code });
  return faux.fauxAssistantMessage(call, { stopReason: "toolUse" });
}

export default {
  async fetch(request, env) {
    const agent = env.AGENT.getByName(new URL(request.url).pathname);
    if (request.method === "POST") return new Response(await agent.ask(await request.text()));
    return Response.json(await agent.memory());
  },
};
```

and this next to it as `wrangler.jsonc`:

```jsonc
{
  "name": "agent",
  "main": "index.js",
  "compatibility_date": "2026-01-01",
  "compatibility_flags": ["nodejs_compat"],
  "durable_objects": { "bindings": [{ "name": "AGENT", "class_name": "Agent" }] },
  "migrations": [{ "tag": "v1", "new_sqlite_classes": ["Agent"] }],
  "worker_loaders": [{ "binding": "LOADER" }]
}
```

Pi comes as packages, so this folder [needs a build](guides/deploy.md):

```sh
echo '{}' > package.json
bun add agents@0.39 @earendil-works/{pi-durable,pi-ai,pi-schema,chord}@1.12
bun add -d wrangler
WRANGLER_SEND_METRICS=false akua deploy
```

Ask it with `curl -d "How many Fridays are in 2027?" http://agent.localhost:4400/ana`. Open the same address in a browser to see everything it remembers. Every other address is an agent of its own.

We ran this on a Mac and killed the program in the middle of the work, thirteen times in all:

- **While the model was thinking:** Pi asked it again and then answered.
- **While the code was running,** which we had slowed down for this: Pi asked the model again and ran the code again. The first answer of the model was a second old and not stored yet. Here that does no harm, because the code can touch nothing.
- **While a tool was running that pays,** and so is not marked `safe`: it paid once, every time. akua lets nothing out of an object before its memory is stored. Pi then told the model that the tool was interrupted.

The waiting `curl` broke off each time, but the answer was in the memory afterwards. When somebody asked again, the agent went on within four seconds. When nobody did, it went on by itself after half a minute.

A real model goes where `standIn` is. It needs a key, and akua has no safe place for one yet. We have not tried a real model, and we have not tried OpenCode. Pi Durable is [still experimental](https://developers.cloudflare.com/agents/harnesses/pi/), so its calls may change. This was version 1.12.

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
- **Hard:** Anyone who may push can name a branch as they like. If the preview of a branch `admin` were called `shop-admin`, it would replace a real app of that name, without your yes. A name like `feature/x` must first be turned into one that works as an address. If two versions of `main` wait at once, they share one preview. So a yes must name the version you saw, and an old yes must never replace a newer version. And everything that is not JavaScript, such as `cargo` or `docker build`, needs a container.

These two ran in the experiment. The previews have dots in their names, because no app can have one:

```js
import { WorkflowEntrypoint } from "cloudflare:workers";

// Runs whenever someone pushes code.
export class Push extends WorkflowEntrypoint {
  async run({ payload: { app, branch, commit } }, step) {
    const version = await step.do("build and test", () => this.env.BUILDER.build(app, commit));
    await step.do("ship", async () => {
      if (branch === "main") await this.env.DEPLOY.create({ id: version, params: { app, version } });
      else await this.env.CLOUD.deploy(`${branch}.preview.${app}`, version);
    });
  }
}

// Runs when the main branch has a new version.
export class Deploy extends WorkflowEntrypoint {
  async run({ payload: { app, version } }, step) {
    await step.do("preview", () => this.env.CLOUD.deploy(`preview.${app}`, version));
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
- **Hard:** The runtime inside akua still needs changes for it, which our test code imitated. The pods need disks. And we have only tried it on one server.

### Tailscale

Laptop, server and office in one private network, with names instead of addresses.

- **How:** One object per network, with its members, addresses and names. The machines follow it. The data goes directly between them, never through the object.
- **Uses:** [WireGuard](https://www.wireguard.com). <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> `HOSTS`. Pattern 2. In our experiment a script did the part of the object.
- **Hard:** Two machines that are both behind a router that lets nothing in. WireGuard alone does not connect them. [iroh](https://docs.iroh.computer/what-is-iroh), which connects the machines of akua, is made for that.

## A part is still coming

<img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> All eight need something that akua does not have yet.

### boat.dev: a computer for every agent

One call, and shortly after an agent has a Linux computer of its own.

- **How:** One object with one container per computer: whose it is, how long it runs, when it sleeps. A second class in the same script is the API that creates and lists them all. Before a computer sleeps, its object saves the folder of the agent. Afterwards the files are back, but running programs are not.
- **Uses:** <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> Containers. Patterns 1 and 2.
- **Hard:** If a machine dies, everything since the last copy of the folder is gone, so copy it often. Whoever reaches the API can use every computer, so check who asks. And computers for strangers belong on machines that cannot read the data of the cloud, which akua does not have yet.

The [agent with Pi](#an-agent-of-your-own-with-pi-or-opencode) borrows a computer for a few minutes. This is for agents that need a whole one all the time.

### Lovable or v0: one sentence, one app

"Build a holiday planner for our team." A little later it is there, private, with its own data, and everybody can change it with one more sentence.

- **How:** One object per project, with the conversation and the code in Git. An AI model writes the code. It runs at once as a Dynamic Worker, as a preview. A yes turns it into a real app.
- **Uses:** Git storage, Dynamic Workers. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> An interface through which an app may deploy other apps. Patterns 1 and 3.
- **Hard:** The new code may only do what you allow it. And the model comes from a provider, or from the next idea.

### An AI of your own

The computer with the graphics card under the desk becomes the AI for the whole team. No question goes to a provider of AI.

- **How:** A ready-made server for models runs there, such as [vLLM](https://docs.vllm.ai) or [Ollama](https://docs.ollama.com). An app takes the questions, puts them in line, counts who uses how much, and passes them on through iroh. No open port.
- **Uses:** Durable Objects for the line. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> `HOSTS`, for the connection to that computer. Pattern 2.
- **Hard:** One card is soon busy. And if that computer is off, the AI is gone, unless you have a second one.

### Neon: Postgres that sleeps

An app asks for a Postgres and has one. When nobody asks it anything, nothing runs. A branch of the database for a test takes little space.

- **How:** One object per database, and next to it an unchanged Postgres in a container. A second class in the same script is the API: create, list, branch. The object listens to Postgres like a second Postgres would, and stores every change. Only when a change is safe there does Postgres say "saved". If the machine dies, a new Postgres starts from the last copy and these changes.
- **Uses:** R2 for the copies. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> Containers, and bindings of your own such as `env.POSTGRES`. Patterns 1 and 2.
- **Hard:** This is only an idea: we have tried none of it, and above all we do not know how fast it can write. After every sleep the whole database has to be loaded again, so a large one wakes up slowly. A branch saves space in the bucket, but needs a Postgres and a disk of its own while it runs.

If SQLite is enough for you, take [`examples/database`](../examples/database). It runs today.

### Okta or Cloudflare Access

A door in front of every app: "The team may enter, guests until Friday."

- **How:** An app in the door checks every request, and tells the app behind it who is there.
- **Uses:** The door that akua has. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> A domain of your own, and rules that you write.
- **Hard:** A mistake here lets strangers in, so the door stays shut when that app does not answer. The app behind it must only believe the door, and the door has to remove any name a visitor sends along. Programs on the same machine can go around the door today.

### Autoscaling, with your own machines

On a normal day everything runs on your own machines. On Black Friday the cloud rents ten servers, and gives them back on Monday.

- **How:** A Cron job looks at the load every minute, orders servers from a provider and adds them, within fixed limits for money and number.
- **Uses:** Cron. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> `HOSTS`, a way to order servers from code, and taking a machine out. Patterns 2 and 3.
- **Hard:** It costs money, so it needs a hard limit. After a crash the same order can go out twice, so it needs a fixed number too. And a server may only go back when all its data is somewhere else.

### A till that sells without internet

500 shops with three small computers each. If the internet is gone, a shop goes on selling, and settles with head office afterwards.

- **How:** Every shop is a small cloud of its own. Each sale is stored in an object there first. An alarm sends it on to head office, again and again until head office confirms it.
- **Uses:** Durable Objects with an alarm. <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> Storage on your own machines, and a view of many clouds.
- **Hard:** A sale can arrive twice, so each needs a number by which head office knows it. Two shops can sell the same last piece. And the tills have to reach the cloud inside the shop, for which there is no plan yet.

### Cloudflare

An agency gives every customer a small cloud. When the customer sleeps, it sleeps too.

- **How:** One object per customer, with limits and the bill, and a runtime of its own behind a wall of its own.
- **Uses:** <img src="images/coming.svg" alt="coming" height="18" align="absmiddle"> Code of strangers, billing, networks of their own. Patterns 1 and 2.
- **Hard:** Code of strangers is the most dangerous thing on this page. That is why it comes last.

## Possible too, but not our strength

In the end these run on servers as well, so you could build them. Others are simply better placed.

- **A CDN:** a small cache on servers in several places. The code is the easy part. It only gets fast with many places, and with a way to send each visitor to the nearest one. [Cloudflare has hundreds](comparison.md#together-with-cloudflare).
- **Reports over huge amounts of data, and training AI models:** many containers, and one head that shares out the work. With very much data, what counts most is the connection between the machines.

## The next one is yours

Take a product you know and ask three questions:

1. **What is the one thing?** A document, a shop, a cluster. It gets an object.
2. **Which hands does it need?** Begin with the cheap ones. Only what cannot be a script goes into a container, and the object looks after it.
3. **What wakes it, and who has to say yes?** That becomes a Workflow.

Then [start with an app](getting-started.md), or see [which building blocks work](reference/workers.md).

The names on this page belong to their owners. We use them only to say what kind of thing we mean. None of these companies is involved in this project or endorses it.
