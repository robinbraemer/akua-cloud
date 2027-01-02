# A machine fails

How the others notice, who takes over, and why nobody writes twice.

A machine that dies does not say so. It just stops answering. Everything here follows from this one difficulty: from outside, dead and cut off look the same.

## The six seconds

| Time | What happens |
| --- | --- |
| **0 s** | The machine stops. Whoever needs an object that was open there waits |
| **0 to 5 s** | Its lease is still valid. Every machine has one and renews it all the time. Until this one is over, nobody may take its objects |
| **After 5 s** | It is over. Another machine takes over: it fetches what is in the storage and adds the newest writes, which it has kept as a copy |
| **About&nbsp;6&nbsp;s** | The object opens, with a new number. All who waited get their answer |

Objects on the other machines go on the whole time. In our test the longest pause was 6.2 seconds, and none of 4,563 confirmed orders was missing. It was one run with two virtual machines.

Could it be faster? Yes, with a shorter lease. But then a machine that only stutters for a moment would lose its objects. Five seconds is a middle way.

## Dead, or only cut off?

Perhaps somebody only pulled the network cable. Then the machine is alive and believes that its objects are still its own. If both wrote now, there would be two truths.

> Picture: Three steps. The line to the left machine is cut, but it still runs. After its lease is over, the other one takes the object, with the number 8. When the line is back, whoever still says 7 is refused.

Three things prevent it, one behind the other:

1. **The machine stops by itself.** If it cannot renew its lease in time, its runtime ends. It confirms nothing any more.
2. **The others wait for proof.** They do not compare clocks, because those can be wrong. They go by the clock of the machine that is gone, as far as they know it, and leave a little room.
3. **Every owner gets the next number.** Whatever still arrives with an old number is refused.

One gap is known: a virtual machine whose clocks all stood still can answer with old values for a moment after it wakes up. [Known limits](https://robinbraemer.github.io/akua-cloud/status.md#known-limits)

## The answer got lost

This one is yours, because no cloud can solve it for you. The order is stored on both machines, and just before the answer leaves, the machine dies. **The order counts, and the customer sees an error.** So they click again, and now there are two.

We have seen exactly that in our tests. The way out is old and simple: whoever sends the order gives it a number, and uses the same number when trying again.

```js title="index.js"
import { DurableObject } from "cloudflare:workers";

export class Shop extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    ctx.storage.sql.exec(
      "CREATE TABLE IF NOT EXISTS orders (id TEXT PRIMARY KEY, what TEXT)",
    );
  }

  // The page makes the id with crypto.randomUUID(), once for each order.
  order(id, what) {
    this.ctx.storage.sql.exec(
      "INSERT OR IGNORE INTO orders VALUES (?, ?)", id, what,
    );
  }
}
```

The second try finds the number and changes nothing. After that you can repeat anything, as often as you like.

## When more goes wrong

| What | What happens |
| --- | --- |
| **The second machine dies too** | Everything stops until one is back. If all come back, nothing is missing. If only one does, it waits five minutes for the other and then starts alone. The last writes can be missing, and `akua` says so |
| **A copy is damaged** | Every copy has a checksum. A damaged one counts like none, and the next good one is taken |
| **Two good copies differ** | The object stays closed until you decide. So far it has never happened by itself |
| **The machine is only slow** | Nothing is taken over, because it still renews its lease. Its objects are slow for everybody |
| **The bucket is out of reach** | After about five seconds the runtime stops everywhere, because nobody can renew a lease. It starts again when the bucket is back |

The last line is the weakest point today, and the reason for [storage on your own machines](https://robinbraemer.github.io/akua-cloud/status.md#roadmap). [What to do in each case](https://robinbraemer.github.io/akua-cloud/run/machines.md#when-a-machine-fails)

The same as a story: [a machine dies, the shop keeps selling](https://robinbraemer.github.io/akua-cloud/stories/a-machine-dies.md).
