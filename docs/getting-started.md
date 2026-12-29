# Getting started

First on your laptop, then on servers. The steps on the laptop need a Mac: `akua up` was tested on Apple silicon only. A Linux laptop can already be the remote control for servers, but not a cloud of its own.

## Build it

There is no download yet.

```sh
sh scripts/build.sh
export PATH="$PWD/akua/target/release:$PATH"
```

This needs [Rust](https://rustup.rs) and a C compiler (on a Mac: `xcode-select --install`). It builds cello first and then akua, which carries cello inside. The result is one file of about 44 MB. `JOBS=2 sh scripts/build.sh` leaves more of the machine to you.

## Your first cloud

```sh
akua up
```

This starts akua in the background, without root, and akua starts cello. Everything listens on `127.0.0.1` only and lives in `~/.config/akua`. Run it again whenever you like: what runs already is left alone. After a restart of the Mac, run it once more.

```sh
cd examples/guestbook
akua deploy
akua open guestbook
```

`akua open` shows `http://guestbook.localhost:4400` and stays in the foreground. Names under `localhost` point to your own machine, so nothing has to be set up. Without a name, `akua open` shows the only app there is, or a list.

## Your own project

akua reads the `wrangler.jsonc`, `wrangler.json` or `wrangler.toml` you already have.

- **Plain JavaScript in one file** needs nothing else.
- **TypeScript or npm packages:** the project needs its own `wrangler`, which akua uses to build it. Nothing is sent to Cloudflare.

  ```sh
  bun add -d wrangler     # or npm install -D wrangler
  akua deploy
  ```

We tried one project with TypeScript, KV, D1, R2, a queue and static files on the laptop. It ran without a change. Which Cloudflare features exist at all is up to cello: see its [list of supported services](../cello/README.md#supported-cloudflare-services--apis). What it does not know is refused at deploy.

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

## On servers

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/laptop-to-servers-dark.svg">
  <img src="images/laptop-to-servers.svg" alt="Today there are two ways to run akua: a cloud on a Mac with its data on the local disk, or a cloud on Linux servers with its data in a bucket. Moving from one to the other with all data is planned.">
</picture>

You need:

- **One or more Linux servers** with systemd and root. We test on ARM (arm64). x86-64 should build the same way, but nobody has tried it yet.
- **UDP port 7443** open between the servers and from your laptop. No other port.
- **A bucket that can write conditionally**, with an access key for only this bucket. Amazon S3 and Cloudflare R2 can. [Backblaze B2, Hetzner and DigitalOcean Spaces cannot](https://cello.ryuzcorp.com/guides/storage), and akua refuses them. We tested with a small S3 server of our own, not with a real provider yet.

Build `akua` on a server with `sh scripts/build.sh` and copy the file `akua/target/release/akua` to the others.

**1. On the laptop, ask for the first command.** A laptop steers one cloud per `AKUA_HOME`. Give the servers a folder of their own, and set it in every terminal in which you mean the servers:

```sh
export AKUA_HOME=~/.config/akua-servers
akua
```

It prints a command that already contains your public key.

**2. On the first server**, run it with the details of your bucket:

```sh
sudo AKUA_BUCKET=s3://my-bucket S3_ENDPOINT=https://… \
  AWS_ACCESS_KEY_ID=… AWS_SECRET_ACCESS_KEY=… \
  ./akua up --owner YOUR_KEY
```

It checks the bucket, sets up two systemd services and prints the address of the server. If your provider wants a region, add `AWS_REGION=…`.

**3. On the laptop**, deploy with that address. You need it only this once:

```sh
akua deploy --server ADDRESS
```

**4. Add a second server.** `akua invite` on the laptop prints a command for it. The invitation is valid for one hour and for one server.

```sh
akua invite                    # laptop
sudo ./akua up INVITATION      # new server
```

**5. Pull the plug.** Leave `akua open` running, switch one server off and reload the page. It pauses for about six seconds and goes on with all data. `akua` says which server is gone. Switch it on again and it joins by itself.

Next: [operations](operations.md).
