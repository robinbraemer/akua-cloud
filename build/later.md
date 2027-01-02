# Do something later

An alarm for one thing, and a cron for every morning. Both ring even if the machine was off in between.

"Remind me in an hour." "Send the report every morning at seven." You do not need a program that runs all the time and looks at the clock.

| You want | Take |
| --- | --- |
| Something for **one thing**, once: this reminder, this order | An alarm in its object |
| Something for **the whole app**, again and again | A cron |
| Work that **may wait a moment**, but must not get lost | A [queue](https://developers.cloudflare.com/queues/) |

## An alarm for one thing

A kitchen timer. Each timer is an object, and the object sleeps until it rings.

```js title="timer/index.js"
import { DurableObject } from "cloudflare:workers";

export class Timer extends DurableObject {
  async start(seconds) {
    this.ctx.storage.kv.put("state", "waiting");
    await this.ctx.storage.setAlarm(Date.now() + seconds * 1000);
  }
  alarm() {
    this.ctx.storage.kv.put("state", `rang at ${new Date().toISOString()}`);
  }
  state() {
    return this.ctx.storage.kv.get("state") ?? "not set";
  }
}

export default {
  async fetch(request, env) {
    const timer = env.TIMER.getByName(new URL(request.url).pathname);
    if (request.method === "POST") await timer.start(Number(await request.text()));
    return new Response(`${await timer.state()}\n`);
  },
};
```

```jsonc title="timer/wrangler.jsonc"
{
  "name": "timer",
  "main": "index.js",
  "compatibility_date": "2026-01-01",
  "durable_objects": { "bindings": [{ "name": "TIMER", "class_name": "Timer" }] },
  "migrations": [{ "tag": "v1", "new_sqlite_classes": ["Timer"] }]
}
```

After `akua deploy timer` and `akua open timer`, in another window:

```console
$ curl -d 10 http://timer.localhost:4400/tea
waiting
$ sleep 12; curl http://timer.localhost:4400/tea
rang at 2027-01-01T09:30:10.004Z
```

**Try it with the cloud off.** Set a timer for ten seconds, type `akua down`, wait, and type `akua up`. It rings right after the start, late but not lost. In our test it took less than a second.

- **An object has one alarm.** Setting it again moves it. If one object needs several, write the times into a table, always set the alarm to the next one, and set it again when it rings.
- **It may ring twice.** If the machine dies while `alarm()` runs, it runs again. Above, that does no harm. If you send a mail, send a number with it that stays the same, so that the other side knows it already.
- **If `alarm()` fails, it is tried again,** a few times and with longer and longer breaks.

## A cron for the whole app

Every working day at seven a new page in the diary:

```js title="morning/index.js"
import { DurableObject } from "cloudflare:workers";

export class Diary extends DurableObject {
  write(day) {
    this.ctx.storage.kv.put(day, "Good morning");
  }
  days() {
    return [...this.ctx.storage.kv.list()].map(([day]) => day);
  }
}

export default {
  async scheduled(event, env) {
    const time = new Date(event.scheduledTime).toISOString();
    await env.DIARY.getByName("mine").write(time);
  },
  async fetch(request, env) {
    return Response.json(await env.DIARY.getByName("mine").days());
  },
};
```

```jsonc title="morning/wrangler.jsonc" {5}
{
  "name": "morning",
  "main": "index.js",
  "compatibility_date": "2026-01-01",
  "triggers": { "crons": ["0 7 * * MON-FRI"] },
  "durable_objects": { "bindings": [{ "name": "DIARY", "class_name": "Diary" }] },
  "migrations": [{ "tag": "v1", "new_sqlite_classes": ["Diary"] }]
}
```

The five fields are minute, hour, day, month and weekday.

`* * * * *` means every minute. Take that while you try it.

- **The clock is UTC,** as on Cloudflare. In Berlin this one rings at eight in winter and at nine in summer.
- **It runs once,** no matter how many machines you have.
- **If the cloud was off,** one missed run is made up for, and not all of them. In our test it was the first one it had missed. So a cron that rings every minute does not ring sixty times after an hour.
- **`scheduledTime` is when it should have rung,** not when it did. The diary uses it as the name of the page. So if the same run comes twice, there is still only one page.

## Which of the two?

A cron that looks every minute whether something is due works, but it asks a thousand times for nothing. If the time belongs to a thing, let the thing set its own alarm.

If "later" has several steps, or a person has to answer in between, take a [Workflow](https://robinbraemer.github.io/akua-cloud/build/ask-a-person.md).

## Known limits

After a hard crash, an object that waits for an alarm [may wake up late](https://robinbraemer.github.io/akua-cloud/status.md#known-limits).
