# Wait for a yes

Work in steps that survives a crash and can wait a week for a person.

Your app wants to order something for 400 euros, and somebody has to agree. That can take a minute or a week. In between the machine may restart, and nothing must be ordered twice.

For this there are [Workflows](https://developers.cloudflare.com/workflows/): a function that remembers which steps it has done.

> Picture: Trigger, steps, a yes. A message comes in and wakes a workflow. It remembers every finished step, so it goes on at the right place after a crash. Then it waits until a person says yes, even if the program is killed in the meantime.

## The app

```js title="purchase/index.js"
import { WorkflowEntrypoint } from "cloudflare:workers";

export class Purchase extends WorkflowEntrypoint {
  async run({ payload, instanceId }, step) {
    let answer;
    try {
      answer = await step.waitForEvent("a yes", {
        type: "answer",
        timeout: "7 days",
      });
    } catch {
      return "Nobody answered, so nothing was ordered";
    }
    if (answer.payload !== "yes") return "Somebody said no";

    return step.do("order", async () => {
      // Here you call the shop. Send instanceId with it as the order number.
      return `Ordered: ${payload}, number ${instanceId}`;
    });
  }
}

export default {
  async fetch(request, env) {
    const { origin, pathname } = new URL(request.url);
    const text = request.method === "POST" ? await request.text() : undefined;

    if (pathname === "/") {
      if (!text) return new Response("What do you need?\n");
      const { id } = await env.PURCHASE.create({ params: text });
      return new Response(`${origin}/${id}\n`);
    }

    const purchase = await env.PURCHASE.get(pathname.slice(1));
    if (text) await purchase.sendEvent({ type: "answer", payload: text });
    return Response.json(await purchase.status());
  },
};
```

```jsonc title="purchase/wrangler.jsonc"
{
  "name": "purchase",
  "main": "index.js",
  "compatibility_date": "2026-01-01",
  "workflows": [
    { "name": "purchase", "binding": "PURCHASE", "class_name": "Purchase" }
  ]
}
```

Read `run` from top to bottom, as if nothing could ever go wrong. That is the point of it.

## Try it

After `akua deploy purchase` and `akua open purchase`, in another window:

```console
$ curl -d "a new coffee machine" http://purchase.localhost:4400/
http://purchase.localhost:4400/3f0c…
```

That address belongs to this one purchase. Whoever has to agree gets it. Now it waits:

```console
$ curl http://purchase.localhost:4400/3f0c…
{"status":"waiting","output":null}
```

Type `akua down` and `akua up`, if you like. Then say yes:

```console
$ curl -d yes http://purchase.localhost:4400/3f0c…
$ curl http://purchase.localhost:4400/3f0c…
{"status":"complete","output":"Ordered: a new coffee machine, number 3f0c…"}
```

A second yes changes nothing. The purchase is over.

## What to know

- **After a crash `run` starts again from the top.** Finished steps are not done again, their result is simply there. So everything that reaches the outside belongs into a `step.do`, and also everything that is different each time, such as the date.
- **A step may run twice,** if the power goes after the shop got the order and before the step was noted. That is why the number goes along. The shop sees the same number and knows: I have this one.
- **Always say how long you wait.** Without a `timeout` it is over after 24 hours, and a long weekend is longer than that.
- **Ask before you spend, and not while.** What was done before the question cannot be taken back by a no.

## Who said yes?

In this example: whoever knows the address. Today only you can open your apps, so that is you. As soon as others can, look at three things:

1. **Check who it is,** and write it down with the answer.
2. **Only a click may count, not a visit.** Mail and chat programs open links by themselves to show a preview. That is why the yes above is a `POST`.
3. **Show what exactly the yes is for.** If the purchase changes afterwards, it needs a new one.

This is also how a [deploy with a yes](https://robinbraemer.github.io/akua-cloud/shape/who-may-do-what.md) will work.
