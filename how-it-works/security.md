# Security

What protects your cloud today, and what does not yet. Nobody outside the project has reviewed it, so do not put anything in it that must not leak.

## Who may do what

Everybody is a key (Ed25519), created on the machine itself. The private part never leaves it.

| Who | May |
| --- | --- |
| **The owner**, the machine whose key was given to the first `akua up` | everything: deploy, open, invite, look, open a closed object again |
| **A machine of the cloud** | exchange the list of machines, forward traffic of cello. With that and the keys it holds, it can reach everything |
| **Anybody else** | show an invitation, nothing more |

An invitation is a random secret, valid for one hour and one machine. The cloud keeps only its hash. A machine that joins receives the keys of the bucket, so invite only machines you would trust with everything, [for good](#known-gaps).

## What is reachable

- **From outside:** UDP port 7443 on each Linux machine, where only known keys get further. No HTTP port is open to the network.
- **On the machine itself:** cello listens on local addresses. **Every user and program on the same machine can reach the apps there.** This is true on Linux and on a Mac.
- **In the browser:** the door answers only to names under `localhost`, and refuses form posts, WebSockets and embedded content from foreign pages. Otherwise any website you visit could use your private apps.
- **Outwards:** apps reach the internet, but no private addresses. cello itself enforces this, not a firewall.

## Where your data is

- **On a single Mac:** in one folder on its disk. akua makes no copy anywhere else.
- **On several machines:** on their disks and in the bucket, where all of it ends up. The provider of the bucket can read it, see [known gaps](#known-gaps).
- **Not with us.** akua talks to your machines and your bucket. There is no server of ours and no account, and akua itself sends no usage data. What your apps send out is up to them.
- **One exception while you deploy:** If your project has a `package.json`, akua builds it with your own wrangler, which sends usage data to Cloudflare unless you set `WRANGLER_SEND_METRICS=false`. We read this in the documentation of wrangler and did not record the traffic.

**Can everything stay in Europe, without an American company?** Your machines can be anywhere. The bucket is the hard part: Amazon and Cloudflare are American companies, and Hetzner's storage [cannot do what cello needs](https://cello.ryuzcorp.com/guides/storage). You can run an S3 server of your own, which is what we did in our tests with several machines, with [versitygw](https://github.com/versity/versitygw). It is then one more machine to look after. If it is out of reach, your apps stop. And it holds all your data, so if its disk dies without a copy, your cloud is gone. We have not tried a European provider. Doing without the bucket is the [next step](https://robinbraemer.github.io/akua-cloud/status.md#roadmap).

## On the wire

All machines, yours included, speak QUIC with TLS 1.3 through iroh. In a test with the same settings the key exchange was X25519 with ML-KEM-768, which is meant to resist quantum computers. The signatures (Ed25519) are not. Connections to the bucket use HTTPS if your `S3_ENDPOINT` does.

## Known gaps

Ordered by how much they should worry you.

1. **A machine that was once part of your cloud cannot be shut out.** There is no way to remove it. It keeps its place in the list, the link to the others and the secret that commands cello, and it could bring in further machines. New keys for the bucket do not help. If you suspect one, start [a new cloud](https://robinbraemer.github.io/akua-cloud/run/machines.md#take-a-machine-out-for-good). We know this from reading our code, nobody has tried it. Planned: `akua host remove`.
2. **The bucket is readable for whoever has access to it.** Code, data of all apps and their secrets are in it without encryption of our own. This includes the provider. Next: your machines keep the data themselves, and akua encrypts every copy that leaves them.
3. **cello and akua run as the same Linux user.** If somebody breaks out of the JavaScript engine, they can read the key of the machine and of the bucket. systemd limits what they can write there, but there is no second wall. Planned: a user of its own and a sandbox.
4. **All apps of a cloud trust each other.** They share one process. Never run code of strangers. cello [says the same](https://github.com/robinbraemer/akua-cloud/blob/main/cello/website/docs/concepts/security-boundary.md). KV, D1, R2 and queues with the same name are shared between them on purpose.
5. **One key owns everything.** It is a file on your machine, readable by programs running as you. There is no second key, no confirmation for dangerous steps, and no recovery if it is lost. Planned: dangerous steps only with a fingerprint, and a second way on paper.
6. **No place for secrets.** An API key in `vars` is plain text in your project and in the storage.
7. **Errors are shown in full.** If an app throws, whoever opened it sees the whole text of the error, with any secret in it. Today that is you, or a program on the same machine.
8. **No protection against somebody who deletes, changes or restores files in the bucket**, and no backup. Checksums find damage, not a forgery.
9. **Updates are up to you.** cello contains V8, which regularly needs security fixes. Nobody tells you yet when there is one.
10. **No protection against floods of traffic.** This matters once there is a public entrance.

## Reporting a problem

Please report it privately, not in an issue: [how](https://github.com/robinbraemer/akua-cloud/blob/main/.github/SECURITY.md).
