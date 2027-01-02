# What a script can do is not in the base

One question decides what we build into akua and what stays an app.

## The question

Everybody who builds a cloud gets the same requests: teams, approvals, backups at night, a warning by mail. Each is reasonable. Where do they go?

## What we chose

**Can a script do it? Then it is a script.** Into the base comes only what no script can do, or what has to work while every script is broken.

What this meant so far:

| The wish | What the base got for it |
| --- | --- |
| Keep the code of an app next to it | Nothing. Git is already in the runtime |
| React when somebody pushes code | Nothing. The runtime sends a message, and an ordinary app receives it |
| A preview for each branch | Nothing. The same app under a second name has data of its own |
| Rules like "not on Fridays" | Nothing. [An app decides](https://robinbraemer.github.io/akua-cloud/shape/who-may-do-what.md) |
| Let an app publish and take back versions | One thing: [an open API](https://robinbraemer.github.io/akua-cloud/status.md#roadmap) |

The last line shows how it works. All five wishes together needed one new part, and the other four do not even need that. Some of this has [run in experiments](https://robinbraemer.github.io/akua-cloud/status.md#tried-in-experiments).

[coming] The open API and the app that decides are not built yet.

## Why

- **You can change it.** What is in the base, only we can change. A script is yours.
- **It breaks alone.** A mistake in the script for backups stops backups. A mistake in the base stops the shop.
- **We would guess wrong.** Every company approves things differently. A setting covers the cases we thought of. A program covers yours.
- **What is not there needs no update.**

## What others do

- **Cloudflare** builds on its own parts too: their database D1 [is made of](https://blog.cloudflare.com/sqlite-in-durable-objects/) the same objects that customers use.
- **Kubernetes** calls it the [operator pattern](https://kubernetes.io/docs/concepts/extend-kubernetes/operator/): a program that looks after something, the way a person would. There it is an addition to a large base. Here it is the normal way to do things.

## What we give up

- **The first day is emptier.** There is no menu with forty functions. So we write good scripts to start from, and you may throw them away.
- **Two clouds may behave differently.** Whoever helps you has to read your scripts first.
- **It is slower for us to say yes.** "Just put it in" would often be quicker than finding the smallest part that makes it possible.

## What would change our mind

For a single thing: when three different people write the same script and all of them get the same part wrong. Then a piece is missing in the base.
