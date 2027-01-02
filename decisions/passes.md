# Passes only between clouds

**coming**: Decided, and not built yet. This page shows how it will be.

Inside one cloud every agent has its own key and one line that says what it may do. Signed passes are for clouds that do not know each other.

## The question

There is an elegant way to give away rights: a signed pass. Whoever holds it shows it, and the machine sees that it is genuine, without asking anybody. The holder can even make a smaller one out of it for a helper. [Biscuit](https://www.biscuitsec.org/) does this well. Do we want it?

## What we chose

**Inside one cloud, no. Between two clouds, yes.**

Inside, every person, agent and app has a key of its own, and each machine has a line for it:

```console
WHO     MAY     ON        UNTIL
agent   shell   mini-pc   15:10
```

To take the right away, you delete the line.

## Why

- **One thing instead of two.** A pass that has been given out is out. To take it back you need a list of all the passes that no longer count. Then you have passes and a list. We only have the list.
- **You can see it.** Who may do what is on the machine. Passes lie with whoever got them, and nobody knows how many there are.
- **It works at once,** on every machine that can be reached. One that is cut off learns it later. A pass would not be better there: both end only when their time is over. That is why each line should have an end.

## Why between clouds after all?

Your supplier's cloud wants to put a file into yours. Your machines do not know its keys, and it cannot ask your apps. There a pass is exactly right: it carries everything with it that your machine needs to check.

A line has the same three parts as a pass: who, what, until when. So a pass can be made out of a line later, and neither your rules nor your apps have to change.

## What others do

- **Biscuit** itself needs such a list as well: every pass has [a number by which it can be refused](https://www.biscuitsec.org/).
- **Cloudflare** gives out [certificates for SSH](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/use-cases/ssh/ssh-infrastructure-access/) that live only for a short time. So hardly anything has to be taken back.

## What we give up

**An agent without a connection to the cloud cannot pass on a smaller right.** It has to ask for a new key first.

## What would change our mind

Exactly that case. If agents really have to share rights while they are cut off, passes come earlier, and also inside one cloud.

Neither the lines nor the passes exist yet. Today [one key may do everything](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#who-may-do-what).
