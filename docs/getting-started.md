# Getting started

You need one computer to begin with. After that, just add machines.

## Build it

There is no download yet, so you build it once.

```sh
sh scripts/build.sh
export PATH="$PWD/akua/target/release:$PATH"
```

This needs [Rust](https://rustup.rs) and a C compiler (on a Mac: `xcode-select --install`). It builds cello first and then akua, which carries cello inside. The result is one file of about 44 MB. `JOBS=2 sh scripts/build.sh` leaves more of the machine to you.

## Your first cloud

On a Mac with Apple silicon, one command is enough. On Linux a cloud needs a bucket for now, see [more machines](#more-machines).

```sh
akua up
```

This starts akua in the background, without root, and akua starts cello. Everything listens on `127.0.0.1` only and lives in `~/.config/akua-cloud`. Run it again whenever you like: what runs already is left alone. After a restart of the Mac, run it once more.

```sh
akua deploy examples/guestbook
akua open guestbook
```

`akua open` shows `http://guestbook.localhost:4400` and stays in the foreground. Names under `localhost` point to your own machine, so nothing has to be set up. Without a name, `akua open` shows the only app there is, or a list. If port 4400 is taken, add `--port 4401` and use that number below.

Try to break it. In a second terminal, sign the guestbook, kill the runtime the hard way and look again:

```sh
curl http://guestbook.localhost:4400 -d Ada          # ["Ada"]
pkill -9 -f cloud/programm/cello
curl --retry 9 --retry-all-errors http://guestbook.localhost:4400     # ["Ada"]
```

`akua down` stops everything and keeps your data.

## Your first service

A service is an app that other apps use. First the service, then the app that binds to it:

```sh
akua deploy examples/database
akua deploy examples/orders
curl http://orders.localhost:4400 -d "one cloud"     # [{"id":1,"item":"one cloud"}]
```

The link between the two is one line in [`examples/orders/wrangler.jsonc`](../examples/orders/wrangler.jsonc):

```jsonc
"services": [{ "binding": "DB", "service": "database", "entrypoint": "Databases" }]
```

`orders` can call the one function that `Databases` offers, and nothing else of that service. You can replace either of them while the other runs.

## Your own project

akua reads the `wrangler.jsonc`, `wrangler.json` or `wrangler.toml` you already have.

- **Plain JavaScript in one file** needs nothing else.
- **TypeScript or npm packages:** the project needs its own `wrangler`, which akua uses to build it. Nothing is sent to Cloudflare.

  ```sh
  bun add -d wrangler     # or npm install -D wrangler
  akua deploy
  ```

We tried one project with TypeScript, KV, D1, R2, a queue and static files. It ran without a change. Which Cloudflare features exist at all is up to cello: see its [list of supported services](../cello/README.md#supported-cloudflare-services--apis). What it does not know is refused at deploy.

You do not have to create databases, KV namespaces or R2 buckets first. The ids in your file can be any text.

## Staging

```jsonc
{
  "name": "shop",
  // …
  "env": { "staging": { /* bindings, as in wrangler */ } }
}
```

```sh
akua deploy --env staging     # becomes the app shop-staging, with data of its own
```

As with wrangler, bindings are not inherited: `staging` names its own.

## More machines

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="images/machines-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="images/machines-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="images/machines-dark.svg">
  <img width="100%" src="images/machines.svg" alt="One machine is a cloud. Others join and do the same work. One goes, and the cloud stays.">
</picture>
</p>

For now, several machines make a cloud of their own: it does not take over what you started on a Mac. That is one of the [next steps](status.md#roadmap), together with doing without the bucket. Today you need:

- **One or more Linux machines** with systemd and root. We test on ARM (arm64). x86-64 should build the same way, but nobody has tried it yet.
- **UDP port 7443** open between them and from the machine you type on. No other port.
- **A bucket that can write conditionally**, with an access key for only this bucket. Amazon S3 and Cloudflare R2 can. [Backblaze B2, Hetzner and DigitalOcean Spaces cannot](https://cello.ryuzcorp.com/guides/storage), and akua refuses them. We tested with a small S3 server of our own, not with a real provider yet.

Build `akua` on one of them with `sh scripts/build.sh` and copy the file `akua/target/release/akua` to the others.

**1. On your machine, ask for the first command.** Each `AKUA_HOME` steers one cloud. Give this one a folder of its own, and set it in every terminal in which you mean it:

```sh
export AKUA_HOME=~/.config/akua-cloud-machines
akua
```

It prints a command that already contains your public key.

**2. On the first machine of the cloud**, run it with the details of your bucket:

```sh
sudo AKUA_BUCKET=s3://my-bucket S3_ENDPOINT=https://… \
  AWS_ACCESS_KEY_ID=… AWS_SECRET_ACCESS_KEY=… \
  ./akua up --owner YOUR_KEY
```

It checks the bucket, sets up two systemd services and prints its address. If your provider wants a region, add `AWS_REGION=…`.

**3. On your machine**, deploy with that address. You need it only this once:

```sh
akua deploy --server ADDRESS
```

**4. Add another machine.** `akua invite` prints a command for it. The invitation is valid for one hour and for one machine.

```sh
akua invite                    # your machine
sudo ./akua up INVITATION      # the new one
```

**5. Pull the plug.** Leave `akua open` running, switch one of them off and reload the page. It pauses for about six seconds and goes on with all data. `akua` says which machine is gone. Switch it on again and it joins by itself.

Next: [operations](operations.md).
