# Show changes at once

Two people have the same page open. One clicks, both see it. And it goes on by itself after a restart.

A vote in a meeting: everybody has the page open, and the numbers move while people click.

For that every browser keeps a line open, a WebSocket. **All lines for one vote end at the same object.** So it knows everybody who is looking, and it has the numbers. There is nothing in between that would have to pass on messages.

## The app

```js title="vote/index.js"
import { DurableObject } from "cloudflare:workers";

const choices = ["Pizza", "Soup"];

export class Vote extends DurableObject {
  fetch() {
    const { 0: browser, 1: here } = new WebSocketPair();
    this.ctx.acceptWebSocket(here);
    here.send(this.numbers());
    return new Response(null, { status: 101, webSocket: browser });
  }
  webSocketMessage(_, choice) {
    if (!choices.includes(choice)) return;
    this.ctx.storage.kv.put(choice, this.count(choice) + 1);
    for (const line of this.ctx.getWebSockets()) line.send(this.numbers());
  }
  count(choice) {
    return this.ctx.storage.kv.get(choice) ?? 0;
  }
  numbers() {
    return JSON.stringify(choices.map((choice) => this.count(choice)));
  }
}

export default {
  fetch(request, env) {
    const vote = env.VOTE.getByName(new URL(request.url).pathname);
    if (request.headers.get("Upgrade") === "websocket") return vote.fetch(request);
    return new Response(page, { headers: { "Content-Type": "text/html" } });
  },
};

const row = (choice) => `<p><button disabled>${choice}</button> <b>?</b></p>`;
const page = `<!doctype html><title>Vote</title>
${choices.map(row).join("")}
<script>
  const buttons = [...document.querySelectorAll("button")];
  const numbers = [...document.querySelectorAll("b")];
  let line;
  (function connect() {
    line = new WebSocket(location.href.replace("http", "ws"));
    line.onmessage = ({ data }) => {
      JSON.parse(data).forEach((number, i) => (numbers[i].textContent = number));
      buttons.forEach((button) => (button.disabled = false));
    };
    line.onclose = () => {
      buttons.forEach((button) => (button.disabled = true));
      setTimeout(connect, 500);
    };
  })();
  buttons.forEach((button) => {
    button.onclick = () => line.send(button.textContent);
  });
</script>`;
```

```jsonc title="vote/wrangler.jsonc"
{
  "name": "vote",
  "main": "index.js",
  "compatibility_date": "2026-01-01",
  "durable_objects": { "bindings": [{ "name": "VOTE", "class_name": "Vote" }] },
  "migrations": [{ "tag": "v1", "new_sqlite_classes": ["Vote"] }]
}
```

## Try it

Type `akua deploy vote` and `akua open vote`, and open `http://vote.localhost:4400/lunch` in two windows next to each other. Click in one, and look at the other. `/dinner` is a vote of its own.

Then type `akua down`. The buttons turn grey. After `akua up` they come back by themselves, with the same numbers.

## Why it works after a restart

Two small things, and both are worth copying:

- **Who connects gets everything first,** and not only what is new. So nobody has to work out what they missed.
- **The browser tries again,** twice a second, until it has a line. A line breaks more often than you think: a laptop is closed, a train goes into a tunnel, you deploy.

## What to know

- **Use `acceptWebSocket`, and not `accept`.** With it the object may sleep while the lines stay open. People who only look then cost very little.
- **A click in the moment of a crash can get lost.** The page does not send it again, because it cannot know whether it was counted. If every click matters, give each one a number and let the object remember the numbers it has seen.
- **Anybody can click as often as they like.** For a real vote the object has to know who is there.
- **One object, one place.** For a vote, a document or a game that is right. If ten thousand people watch the same thing, spread them over several objects.

A bigger example is a [document that several people edit](https://robinbraemer.github.io/akua-cloud/ideas.md#google-docs-or-figma), with the code for it.
