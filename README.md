# akua

**Your own cloud for Cloudflare Workers and Durable Objects. On your laptop in seconds, on your servers when you need it.**

One program turns a Mac, or a few Linux servers, into a cloud for the Worker project you already have: JavaScript or TypeScript, with its database built in. With two servers, one may die and no confirmed write is lost. No Kubernetes, no Docker, no YAML.

```sh
akua up          # a whole cloud on this laptop. No account, no questions
cd my-worker     # any folder with a wrangler.jsonc
akua deploy      # online
akua open        # in your browser, reachable only from this machine
```

> [!IMPORTANT]
> **This is early.** It runs our test apps, not yet anyone's production. The laptop and multi-server parts work and are tested, but **what lies in the bucket is not encrypted yet**, and there is no public entrance or custom domain yet. [What works and what does not](docs/status.md).

## Why look twice

- **State without a database server.** Each Durable Object is a small program with its own SQLite database: one per user, chat room or shop. You write a class, not a schema for a cluster.
- **A server can die at any moment.** With two servers, every write is on two disks before it is confirmed. If one loses power, the other takes over after about six seconds.
- **A broken deploy changes nothing.** Every version is rehearsed before it counts. If it does not start, the old one never stopped.
- **Closed until you open it.** Apps have no public address. You reach them through an encrypted connection that only your key opens.
- **Nothing in the middle to look after.** No control plane, no leading server, no etcd. What the servers have to agree on is in a bucket you own.
- **Made for agents, too.** `akua --json` says what runs, whether a server may fail, and which command to type next.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/failure-dark.svg">
  <img src="docs/images/failure.svg" alt="Three moments: both servers run and each write is on two disks. Server 1 loses power. After about six seconds server 2 owns the object, with every confirmed write.">
</picture>

We tried exactly this: orders came in without a pause while one server lost its network and its power. **4,563 orders were confirmed, none was missing, and the longest pause was 6.2 seconds.** That was one run, with three Linux machines on a single Mac, not real servers in a data center. Every number here comes with such a note, see [measurements](docs/status.md#measurements).

## Try it on a Mac

There is no download yet, so you build it. You need [Rust](https://rustup.rs) and the Xcode command line tools. The first build takes a while, because it includes a JavaScript engine.

```sh
git clone git@github.com:robinbraemer/akua-cloud.git && cd akua-cloud
sh scripts/build.sh
export PATH="$PWD/akua/target/release:$PATH"
```

Start your cloud and bring an app online:

```sh
akua up
cd examples/guestbook
akua deploy
akua open guestbook --no-browser     # leave this running
```

In a second terminal, sign the guestbook. Then kill the runtime the hard way and look again:

```sh
curl http://guestbook.localhost:4400 -d Ada          # ["Ada"]
pkill -9 -f cloud/programm/cello
curl --retry 9 --retry-all-errors http://guestbook.localhost:4400     # ["Ada"]
```

`akua down` stops everything and keeps your data. Messages of the program are in German for now. [Getting started](docs/getting-started.md) goes on from here, with your own TypeScript project.

## Then add servers

You need Linux servers with systemd that reach each other on UDP port 7443, and a bucket at Cloudflare R2 or Amazon S3.

```sh
# on your laptop: shows the command for the first server, with your key in it
export AKUA_HOME=~/.config/akua-servers
akua

# on the first server, with the program built for Linux
sudo AKUA_BUCKET=s3://… S3_ENDPOINT=https://… \
  AWS_ACCESS_KEY_ID=… AWS_SECRET_ACCESS_KEY=… \
  ./akua up --owner YOUR_KEY

# on your laptop, with the address the server printed
akua deploy --server ADDRESS
akua invite

# on the second server, with the invitation. It is valid for an hour, for one server
sudo ./akua up INVITATION
```

Now switch one off. `akua` on your laptop tells you what is still running and what to do. Everything about running it day to day is in [operations](docs/operations.md).

Moving a cloud from the laptop to servers together with its data is the next thing we build. Today they are two separate clouds.

## How it is built

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/architecture-dark.svg">
  <img src="docs/images/architecture.svg" alt="Two servers, each running akua and cello, joined with each other and with the laptop by encrypted connections. All permanent data is in one bucket.">
</picture>

- **`akua`** is one file for laptop and server. It holds the keys, connects the machines, takes deploys and starts the other half, which it carries inside.
- **[cello](https://github.com/ryuzcorp/cello)** runs your code: Workers, Durable Objects, KV, D1, R2, Queues, Cron. It decides which server owns which object and copies the writes.
- **The door** is a small Worker that every request passes. It finds the app by its name.
- **The bucket** holds everything that has to last. Servers are replaceable.

More pictures, and how a request, a deploy and a failure work in detail: [architecture](docs/architecture.md).

## Compared with what you know

| | What it is best at | What is different here |
| --- | --- | --- |
| **Cloudflare Workers** | The original. [348 cities](https://www.cloudflare.com/network/), protection against attacks, no servers to run | Your servers, your bucket, no account with us. A few locations, not the world |
| **workerd** | Cloudflare's own open-source runtime. It can [form a cluster over a bucket](https://github.com/cloudflare/workerd#clustering-experimental) too, as an experiment | Joining, encryption between servers, private access and rehearsed deploys are included |
| **Kubernetes** | Runs any container, at any size, with a huge ecosystem | Two servers and a bucket, where a highly available cluster needs [at least three](https://kubernetes.io/docs/setup/production-environment/tools/kubeadm/ha-topology/) machines. But only Workers, no containers |
| **Coolify, Dokku** | Ready-made apps, databases and any Dockerfile on your own server | State survives a dead server. In Coolify, apps with persistent storage [cannot run on several servers](https://coolify.io/docs/knowledge-base/internal/scalability) |
| **Fly.io, Vercel** | Somebody else runs it, in many regions | You run it. State is copied for you, while Fly volumes [are not](https://fly.io/docs/volumes/overview/) |

**Do not use it (yet)** if you need production today, visitors from the internet, existing Docker apps or Postgres, code of strangers on your servers, or an audience all over the world. The [full comparison](docs/comparison.md) says where each of the others is the better choice.

## Documentation

| | |
| --- | --- |
| [Getting started](docs/getting-started.md) | From nothing to your own app, on the laptop and on servers |
| [Operations](docs/operations.md) | Add, lose and update servers, costs, finding out what is wrong |
| [Architecture](docs/architecture.md) | How requests, writes, failures and deploys work |
| [Security](docs/security.md) | Who can do what, and the gaps we know |
| [Status and roadmap](docs/status.md) | What works, what is planned, what we measured |
| [Contributing](CONTRIBUTING.md) | Build, test, find your way in the code |

## Standing on

akua is a small layer on top of other people's work. **[cello](https://github.com/ryuzcorp/cello)** by Ryuz Corp. does the hard part. It is based on **[celld](https://github.com/denoland/celld)** by Deno Land Inc. Both follow the programming model of Cloudflare, whose open **[workerd](https://github.com/cloudflare/workerd)** is the measure for compatibility. **[iroh](https://github.com/n0-computer/iroh)** by n0 connects the machines. None of them is involved in or endorses this project.

## License

- `cello/` is under the [Apache License 2.0](cello/LICENSE), see its [NOTICE](cello/NOTICE). We changed it: [what and why](docs/cello-changes.md), [which files](cello/MODIFICATIONS.md).
- For everything else, the license is **not decided yet**. Until it is, no permission to use, copy or change it is given.
