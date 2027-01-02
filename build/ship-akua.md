# akua inside your own program

**tried**: It ran in an experiment. Nobody relies on it yet.

You sell software, and your customer wants it on their own computer. Give them one file and one command. They never have to hear the word akua.

Say you sell Kasse, a till for small shops. This is all your customer does:

```console
$ ./kasse install
Kasse is running.

$ ./kasse status
Kasse is running.
If this computer fails, Kasse stops until it is back.
```

No account, no Docker, no database to set up first, and no internet. Inside `kasse` are your app and akua, which runs it.

> Picture: Three steps. In your program are akua and your app, both in one file. Your customer starts it with one command. On their computer runs your app, and nothing leaves the house.

We built exactly this and ran it on a Mac and on Linux, cut off from the internet. akua needed no change for it. [What we found](#what-we-tried)

## What is in it

An app for akua is a folder, and akua is one file that already contains the runtime. So your program only has to carry both, unpack them and call akua.

```text
kasse/
  kasse.ts              your program
  akua                  akua for the computer of your customer
  app/index.js          your app, already built
  app/wrangler.jsonc    its name and its objects
```

The app has to be built already, and without a `package.json` next to it. Otherwise akua looks for wrangler, which your customer does not have.

## The program

Any language will do. Here it is in TypeScript, because [Bun](https://bun.com/docs/compiler/executables) turns this into one file by itself:

```ts title="kasse.ts"
#!/usr/bin/env bun
import { $ } from "bun";
import { existsSync } from "node:fs";
import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import akuaInside from "./akua" with { type: "file" };
import code from "./app/index.js" with { type: "text" };
import settings from "./app/wrangler.jsonc" with { type: "text" };

const home = `${homedir()}/.kasse`;
const env = { ...process.env, AKUA_HOME: `${home}/cloud` };
```

`AKUA_HOME` gives your product a cloud of its own. If your customer already has an akua, the two do not meet. This holds on a Mac, [not yet on Linux](#what-is-still-in-the-way).

**Call akua, and keep its words to yourself.** It says everything it has to say on its own terms, and in German for now. Your customer gets a sentence of yours, and you get the rest as a file:

```ts title="kasse.ts"
const akua = async (words: string[], more = {}) => {
  const { exitCode, stdout, stderr } = await $`${home}/akua ${words}`
    .env({ ...env, ...more })
    .quiet()
    .nothrow();
  if (exitCode === 0) return stdout.toString();
  await writeFile(`${home}/problem.txt`, stderr);
  console.error(`That did not work. Please send us this file: ${home}/problem.txt`);
  process.exit(1);
};
```

**Install** means: unpack, switch on, deploy.

```ts title="kasse.ts"
const install = async () => {
  await mkdir(`${home}/app`, { recursive: true, mode: 0o700 });
  await unpackAkua();
  await writeFile(`${home}/app/index.js`, code);
  await writeFile(`${home}/app/wrangler.jsonc`, settings);

  await akua(["up"]);
  await akua(["deploy", `${home}/app`]);
  console.log("Kasse is running.");
};

/** Only when it is another one: a new file makes akua restart everything. */
const unpackAkua = async () => {
  const inside = Buffer.from(await Bun.file(akuaInside).bytes());
  const known = existsSync(`${home}/akua`) && (await readFile(`${home}/akua`));
  if (known && inside.equals(known)) return;
  await writeFile(`${home}/akua.new`, inside, { mode: 0o755 });
  await rename(`${home}/akua.new`, `${home}/akua`);
};
```

**Status** comes as JSON, so you can say it in your own words:

```ts title="kasse.ts"
const status = async () => {
  if (!existsSync(`${home}/akua`))
    return console.log("Kasse is not installed yet: kasse install");
  const { state, may_lose_a_server } = JSON.parse(await akua(["--json"]));
  if (state !== "app-running")
    return console.log("Kasse is not running. Start it with: kasse install");
  console.log("Kasse is running.");
  if (!may_lose_a_server)
    console.log("If this computer fails, Kasse stops until it is back.");
};
```

[Everything that is in the JSON](https://robinbraemer.github.io/akua-cloud/reference/commands.md#akua)

**Make one file out of it:**

```sh
bun build --compile --outfile kasse kasse.ts
# for Linux, with the akua for Linux next to it
bun build --compile --target=bun-linux-arm64 --outfile kasse kasse.ts
```

## On Linux

There akua becomes a system service, so `kasse install` needs `sudo`. And it has to be told where the data goes. For one machine a file on its own disk is enough. These lines replace `up` and `deploy` from above:

```ts title="kasse.ts"
const installOnLinux = async () => {
  const known = existsSync("/var/lib/akua/owner");
  const key = async () => (await akua(["--json"])).match(/--owner (\w+)/)![1]!;
  const owner = known ? [] : ["--owner", await key()];
  const disk = {
    AKUA_BUCKET: "file:///var/lib/akua/data.sqlite3",
    AWS_ACCESS_KEY_ID: "none",
    AWS_SECRET_ACCESS_KEY: "none",
  };
  await akua(["up", ...owner], known ? {} : disk);
  const address = await readFile("/var/lib/akua/address", "utf8");
  await akua(["deploy", `${home}/app`, "--server", address]);
};
```

That is not pretty. The two keys have to be there although nobody reads them, and the address lies in a file. It works, and it is on [our list](#what-is-still-in-the-way).

**Several machines, so that one may fail,** work without internet too, but today they need [a storage bucket in the house](https://robinbraemer.github.io/akua-cloud/run/without-internet.md#several-machines-in-the-house).

## Let people open it

Your app has no address in the network of your customer. `akua open` makes one, but only on the same computer: `http://kasse.localhost:4400`. For everybody else in the house, your program stands in front:

```ts title="kasse.ts"
/** Only answers on this computer. It is ready as soon as it says something. */
const door = async () => {
  const words = ["open", "kasse", "--no-browser", "--port", "4500"];
  const akua = Bun.spawn([`${home}/akua`, ...words], { env });
  const { done } = await akua.stdout.getReader().read();
  if (done) process.exit(1);
  return akua;
};

const share = async () => {
  await door();
  Bun.serve({
    hostname: "0.0.0.0",
    port: 8000,
    fetch: (request) => {
      const { host, pathname, search } = new URL(request.url);
      const headers = new Headers(request.headers);
      // akua refuses what a foreign website sends through a visitor's browser.
      // Behind this door that is up to us.
      const from = headers.get("Origin");
      if (from && new URL(from).host !== host)
        return new Response("Not from another website", { status: 403 });
      headers.delete("Origin");
      headers.set("Host", "kasse.localhost:4500");
      return fetch(`http://127.0.0.1:4500${pathname}${search}`, {
        method: request.method,
        headers,
        body: request.body,
        redirect: "manual",
      });
    },
  });
};
```

:::caution
From now on everybody in that network reaches your app, so it needs a login of its own. This little door has no HTTPS and passes no WebSockets on. A real one [will be part of akua](https://robinbraemer.github.io/akua-cloud/status.md#roadmap).
:::

## Send an update

Send a new file. Your customer runs `./kasse install` again. The data stays, and if the new version does not start, the old one goes on. When nothing about akua has changed, only your app is replaced. When there is a new akua in it, everything restarts once.

Send one from time to time even if your app has not changed: [the runtime needs its security fixes](https://robinbraemer.github.io/akua-cloud/run/without-internet.md#what-you-take-on).

## Take it away again

On a Mac: `akua down`, then delete the folder. On Linux akua has no command for this yet. Your program stops the services `akua-cello.path`, `akua-cello` and `akua`, and deletes `/var/lib/akua`, `/etc/akua`, `/opt/akua` and the three unit files in `/etc/systemd/system`. **That deletes everything your customer has saved,** so ask twice.

## What we tried

| | Mac | Linux |
| --- | --- | --- |
| Cut off from everything | in a sandbox that allows only the computer itself | a virtual machine that reaches only the network in the house |
| From `kasse install` to a running app | 4.6 to 5.4 s | 2.1 to 2.4 s |
| Update, all data still there | 2.8 to 3.5 s | 0.9 to 1.2 s, with another akua in it |
| A broken update | the old version goes on | the same |
| The runtime killed the hard way | the app comes back with its data | the same |
| Taken away again | nothing left | nothing left |
| Tried to reach the internet | no connection to another computer seen | not one TCP or UDP packet |
| Size of the file | 184 MB | 193 MB |

Five runs each, with an app of one page. On Linux we killed the runtime and sent the broken update once. Of those megabytes akua is 44 to 48, most of the rest is Bun.

It does not show: other people's computers, x86-64, a big app, months without a visit, or two products with akua on the same Linux machine. On Linux we used an akua that is a little newer than the public code.

## What is still in the way

You can work around all of this today, and you should not have to. [coming]

- **The name.** In the list of processes, and on Linux as a service, a user and three folders, it says akua and cello.
- **Only one per Linux machine.** The folders are fixed. A second product with akua in it would find the cloud of the first one.
- **A file as storage** works on Linux, but nothing tells you so, and akua asks for keys that it does not need.
- **Two answers only for people.** You have to read the owner key and the invitation out of a sentence. They are not in the JSON.
- **German messages.** They land in `problem.txt`.
- **No removing on Linux.**

## What the license asks of you

You may [ship akua with your product](https://robinbraemer.github.io/akua-cloud/decisions/license.md), also for money. Put our [license](https://github.com/robinbraemer/akua-cloud/blob/main/LICENSE.md) and the [license](https://github.com/robinbraemer/akua-cloud/blob/main/cello/LICENSE) and [notice](https://github.com/robinbraemer/akua-cloud/blob/main/cello/NOTICE) of cello next to it.
