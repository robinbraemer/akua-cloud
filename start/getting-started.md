# Getting started

You build akua once, start a cloud on your Mac and put an app on it. You need no account and no root.

This page is for a **Mac with Apple silicon**. On Linux a cloud needs a storage bucket for now, see [several machines](https://robinbraemer.github.io/akua-cloud/run/machines.md).

## 1. Build it

There is no download yet. You need [Rust](https://rustup.rs) and a C compiler (`xcode-select --install`).

```sh
git clone https://github.com/robinbraemer/akua-cloud.git && cd akua-cloud
sh scripts/build.sh
export PATH="$PWD/akua/target/release:$PATH"
```

The first build needs almost 3 GB of disk, because a JavaScript engine is part of it. It took 6 minutes 38 seconds on a busy Mac with 12 cores and `JOBS=2 sh scripts/build.sh`, which leaves more of the computer to you. The result is one file, `akua/target/release/akua`. The `export` counts for this terminal only.

## 2. Switch on your cloud

```sh
akua up
```

This starts akua in the background. The program still speaks German: a line with `✓` means it worked, a line with `✗` means it did not, and [troubleshooting](https://robinbraemer.github.io/akua-cloud/reference/troubleshooting.md) explains the messages.

Everything listens on `127.0.0.1` only and lives in `~/.config/akua-cloud`. After a restart of the Mac, run `akua up` again.

## 3. Bring an app online

```sh
akua deploy examples/guestbook
akua open guestbook
```

`akua open` shows `http://guestbook.localhost:4400`, opens your browser and stays in the foreground. Keep it running and use a second terminal for the rest. Names under `localhost` point to your own computer, so there is nothing to set up.

```sh
curl http://guestbook.localhost:4400 -d Ada     # ["Ada"]
```

## 4. Try to break it

Kill the runtime the hard way, and look again:

```sh
pkill -9 -f ~/.config/akua-cloud/cloud/programm/cello
curl --retry 9 --retry-all-errors http://guestbook.localhost:4400     # ["Ada"]
```

## 5. Write your own

An app is a folder with two files. Make a folder `hello` with this `index.js`:

```js
export default {
  fetch: (request) => new Response("Hello from my own cloud\n"),
};
```

and this `wrangler.jsonc`:

```jsonc
{ "name": "hello", "main": "index.js", "compatibility_date": "2026-01-01" }
```

```sh
akua deploy hello
curl http://hello.localhost:4400     # Hello from my own cloud
```

Change the code and deploy again: the new version replaces the old one. If it does not start, the old one goes on.

## Switch it off

`akua down` stops everything and keeps your data. To get rid of it for good, run `akua down` and delete `~/.config/akua-cloud`. That deletes all apps and their data.

## Next

- [Deploy a project you already have](https://robinbraemer.github.io/akua-cloud/build/deploy.md)
- [Let two apps share a database](https://robinbraemer.github.io/akua-cloud/build/shared-database.md)
- [Which parts of Cloudflare Workers work](https://robinbraemer.github.io/akua-cloud/reference/workers.md)
- [How it works](https://robinbraemer.github.io/akua-cloud/how-it-works.md)
