# A machine dies, the shop keeps selling

Ana runs a small shop on two computers in the office. On Friday evening somebody trips over a cable. She finds out from her cloud, not from her customers.

### Friday, 18:00: Everything runs

Two machines, one shop. Ana types one word and knows that she may lose either of them.

```console
$ akua
Everything is running. One machine may fail.

  App      shop
  Machine  mini-pc  running
           server   running
```

A visitor sees:

Order 4,561: a mug

**Confirmed**

### 18:02:10: The cable is out

The mini PC is dark. The shop was running on it.

The order that was confirmed a moment ago is safe. It only counted because it was already in a second place.

A visitor sees (waiting):

Order 4,562: coffee

One moment

### About six seconds later: The server takes over

The server has not heard from the mini PC for five seconds. It adds the newest orders it kept as a copy and opens the shop again. Ana has done nothing, and she does not know about it yet.

A visitor sees:

Order 4,562: coffee

**Confirmed**

### 18:03: Ana looks

One look says what is gone, what still runs, what she may not lose now, and what to do.

```console
$ akua
One machine is gone. The app goes on. If server fails too, the app stops until it is back.

  App      shop
  Machine  mini-pc  gone for 48 s
           server   running

To do:
  Switch mini-pc on again. It joins by itself.
  Or add a new machine.
    akua invite
```

A visitor sees:

Order 4,563: a plant

**Confirmed**

### 18:10: She works on

There is a mistake on the front page. She does not have to wait for the mini PC to fix it.

```console
$ akua deploy
✓ shop is running, after … s (version …)

  akua open shop
```

A visitor sees:

The new front page

### 18:25: The cable is back in

The mini PC starts, joins by itself and already has the new version. Now one machine may fail again.

```console
$ akua
Everything is running. One machine may fail.
```

A visitor sees:

Nothing has changed

The commands work like this today. The program still answers in German, so the English words here are [coming].

## Why nothing is missing

An order counts only when it is also in a second place: on the disk of the other machine, or in the bucket both share. While one machine is gone, that is the bucket. So the server finds everything the shop has confirmed.

Every machine keeps renewing a lease. When it runs out, another one may take over, and every takeover gets a higher number. If the mini PC was only cut off and comes back, its old number is refused. So a machine that was cut off cannot write to orders that have moved on. [One gap is known](https://robinbraemer.github.io/akua-cloud/status.md#known-limits): a virtual machine that was paused can show old values for a moment. [How a failure works, step by step](https://robinbraemer.github.io/akua-cloud/how-it-works.md#a-failure)

## Done when

- [x] **No confirmed order is missing.** 4,563 orders without a pause, then the network off, the programs killed and the machine stopped. 0 were missing. One run.
- [x] **Visitors wait for a few seconds at most.** The longest pause was 6.2 seconds.
- [x] **It does not matter which of the two it is.** The test takes one away, brings it back, and then takes the other.
- [x] **A deploy works while one is missing, and the other gets it later.** Part of the same test.
- [x] **One word tells you what is gone and what to do.** As text for you, and with akua --json for your agent.
- [x] **It also holds when both go down at once.** Both off for 30 seconds, 12,937 writes confirmed, 0 missing. If only one comes back, the last ones can be missing, and akua says so.
- [ ] **It also holds without a rented bucket.** Today the two machines share one at a provider. [coming]

## What this does not show

The two machines were virtual, on one Mac. Nobody has pulled a real plug or tried it in a data center yet. Damaged data on one disk did no harm in our tests, because the other machine had it too. [Every known limit](https://robinbraemer.github.io/akua-cloud/status.md#known-limits) and [every number](https://robinbraemer.github.io/akua-cloud/status.md#measurements) are written down.

To try it yourself: [several machines](https://robinbraemer.github.io/akua-cloud/run/machines.md).
