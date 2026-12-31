# Security

What protects your cloud today, and what does not yet. Nobody outside the project has reviewed it, so do not put anything in it that must not leak.

## Who may do what

Everybody is a key (Ed25519), created on the machine itself. The private part never leaves it.

| Who | May |
| --- | --- |
| **The owner**, the machine whose key was given to the first `akua up` | everything: deploy, open, invite, look |
| **A machine of the cloud** | exchange the list of machines, forward traffic of cello |
| **Anybody else** | show an invitation, nothing more |

An invitation is a random secret, valid for one hour and one machine. The cloud keeps only its hash. A machine that joins receives the keys of the bucket, so invite only machines you would trust with everything.

## What is reachable

- **From outside:** UDP port 7443 on each Linux machine, where only known keys get further. No HTTP port is open to the network.
- **On the machine itself:** cello listens on local addresses. **Every user and program on the same machine can reach the apps there.** This is true on Linux and on a Mac.
- **In the browser:** the door answers only to names under `localhost`, and refuses form posts, WebSockets and embedded content from foreign pages. Otherwise any website you visit could use your private apps.
- **Outwards:** apps reach the internet, but no private addresses. cello itself enforces this, not a firewall.

## On the wire

All machines, yours included, speak QUIC with TLS 1.3 through iroh. In a test with the same settings the key exchange was X25519 with ML-KEM-768, which is meant to resist quantum computers. The signatures (Ed25519) are not. Connections to the bucket use HTTPS if your `S3_ENDPOINT` does.

## Known gaps

Ordered by how much they should worry you.

1. **The bucket is readable for whoever has access to it.** Code, data of all apps and their secrets are in it without encryption of our own. This includes the provider. Next: your machines keep the data themselves, and akua encrypts every copy that leaves them.
2. **cello and akua run as the same Linux user.** If somebody breaks out of the JavaScript engine, they can read the key of the machine and of the bucket. systemd limits what they can write there, but there is no second wall. Planned: a user of its own and a sandbox.
3. **All apps of a cloud trust each other.** They share one process. Never run code of strangers. cello [says the same](../cello/website/docs/concepts/security-boundary.md). KV, D1, R2 and queues with the same name are shared between them on purpose.
4. **One key owns everything.** It is a file on your machine, readable by programs running as you. There is no second key, no confirmation for dangerous steps, and no recovery if it is lost. Planned: dangerous steps only with a fingerprint, and a second way on paper.
5. **No place for secrets.** An API key in `vars` is plain text in your project and in the storage.
6. **No protection against somebody who deletes or restores old files in the bucket**, and no backup.
7. **Updates are up to you.** cello contains V8, which regularly needs security fixes. Nobody tells you yet when there is one.
8. **No protection against floods of traffic.** This matters once there is a public entrance.

## Reporting a problem

There is no address for reports yet. It has to exist before this project becomes public.
