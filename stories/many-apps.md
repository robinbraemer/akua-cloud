# Many apps, all private

The second app needs no second cloud. Every app has its own name and its own data, and a broken one disturbs nobody.

Ana's shop runs. Now she wants a list of what is in the cellar, and a page where the team swaps shifts.

### Monday: Two more apps

```console
$ akua deploy cellar
$ akua deploy shifts
$ akua open
```

She did not order anything, and she did not think about ports. While `akua open` runs, every app has an address, and one page lists them all.

The browser shows (localhost:4400):

**Your apps**

cellar

shifts

shop

### Tuesday: The same word twice

The shop keeps its goods in a class called `Items`. So does the cellar. They do not get in each other's way: what an object remembers belongs to its app.

The browser shows (cellar.localhost:4400):

40 mugs

in the cellar, not in the shop

### Wednesday: First try it next door

A copy for trying out has its own name and its own objects.

```console
$ akua deploy cellar --env staging
✓ cellar-staging is running, after 0.4 s
```

The browser shows (cellar-staging):

0 mugs

### Thursday: One is broken

```console
$ akua deploy shifts
✗ The old version goes on: The new version does not start
```

The others notice nothing. Somebody who is in the middle of an order stays connected.

The browser shows (shop.localhost:4400):

Order: a mug

**Confirmed**

### Friday: Somebody knocks

A guest in the same wifi tries the address of Ana's machine. No door opens there. The apps answer only to the machine itself, and to Ana, through her key.

The guest sees (on the guest's phone):

This page cannot be reached

It works like this today. The program still answers in German, so the English words here are [coming].

## Private does not mean apart

Nobody outside gets in. Inside, the apps of one cloud trust each other: they share one process, and a KV, D1, R2 or queue with the same name is shared on purpose. That is right for your own apps. It is wrong for code of strangers, and [there is no wall for that yet](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#known-gaps).

One app can also [use another one](https://robinbraemer.github.io/akua-cloud/build/shared-database.md) without going through the network.

## Done when

- [x] **Three apps with the same class keep three sets of data.** Part of the test, also for the copy made with --env staging.
- [x] **A broken deploy disturbs nobody.** 5,181 pages of the shop loaded meanwhile in one run, 488 in another, 0 errors.
- [x] **An open connection survives the deploy of another app.** A WebSocket stays open, and the object behind it keeps what it had in memory.
- [x] **From outside there is no door.** The test tries the usual ports from another machine. All are closed.
- [x] **A foreign website cannot use your apps through your browser.** Its requests get no app and no list.
- [ ] **You can remove an app again.** There is no command for it yet. [coming]

## What this does not show

All of this ran on up to three virtual Linux machines on one Mac, for minutes and not for months. And "nobody from outside" does not include other programs on the same machine: those can reach your apps.

To try it yourself: [bring an app you already have](https://robinbraemer.github.io/akua-cloud/build/deploy.md), or [set up staging](https://robinbraemer.github.io/akua-cloud/build/staging.md).
