# One command, one app online

You have a small idea and a laptop. Three commands later it is a page in your browser, without an account and without a server.

Ana wants a page that says how long her shop is open today. She has a Mac, with akua on it.

### First: Two small files

An app is a folder. One file is the code, the other one its name.

```js title="hours/index.js"
export default {
  fetch: () => new Response("Open until six today"),
};
```

```jsonc title="hours/wrangler.jsonc"
{
  "name": "hours",
  "main": "index.js",
  "compatibility_date": "2026-01-01"
}
```

The browser shows (hours):

Nothing here yet

### Then: Switch the cloud on

```console
$ akua up
✓ Your cloud is running, on this computer. Close the lid and it stops.
```

It asks for nothing: no account, no password, no region.

### A blink later: Send the app off

```console
$ cd hours
$ akua deploy
✓ hours is running, after 0.4 s

  akua open hours
```

`akua open` opens the browser, and there it is.

The browser shows (hours.localhost:4400):

Open until six today

### At noon: A mistake

Ana wants to stay open longer, changes the text in a hurry and forgets a bracket.

```console
$ akua deploy
✗ The old version goes on: The new version does not start: SyntaxError: Unexpected token '}'
```

The new version was started once where nobody sees it. It did not start, so it never counted.

The browser shows (hours.localhost:4400):

Open until six today

### A minute later: Now it is right

```console
$ akua deploy
✓ hours is running, after 0.3 s
```

The browser shows (hours.localhost:4400):

Open until eight today

It works like this today. The program still answers in German, so the English words here are [coming].

## Why it is this quick

Nothing has to be packed or started up first. An app is a script, and akua already has the program running that runs it. So there is no image to build, no registry, and no list of things that belong together. If your app should remember something, [that is a few more lines](https://robinbraemer.github.io/akua-cloud/start/getting-started.md), and the data lies right next to it.

## Done when

- [x] **From akua up to the first page takes a moment.** 1.1 seconds in one run, 2.3 in another, on a Mac with akua already on it.
- [x] **A broken version changes nothing.** The test sends one off. The old page and its data stay.
- [x] **Nobody sees an error while you deploy.** 6,028 pages loaded during deploys, 0 errors. One run, on Linux.
- [x] **It comes back after a crash.** The test kills both programs the hard way and restarts the machine.
- [x] **Nobody else gets in.** A foreign computer that knows the address is refused.
- [ ] **You can download akua.** Today you build it once yourself. That took 6 minutes 38 seconds. [coming]

## What this does not show

The page is only for you. It has no address on the internet, and [a domain of your own](https://robinbraemer.github.io/akua-cloud/status.md#roadmap) is still coming. A cloud on a laptop sleeps when the laptop sleeps. On Linux the first `akua up` needs more than one word: root, and [the details of a storage bucket](https://robinbraemer.github.io/akua-cloud/run/machines.md#set-it-up).

To try it yourself: [your first cloud](https://robinbraemer.github.io/akua-cloud/start/getting-started.md).
