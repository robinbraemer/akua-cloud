# You already own a cloud. Switch it on.

akua makes one private cloud out of the computers you already have. When a machine dies, your apps carry on at another one.

## Three commands

```sh
akua up      # this is a cloud now
akua deploy  # your app runs in it
akua open    # see it in your browser
```

This runs today on one Mac. Several Linux machines work too, but there the first `akua up` needs root and the details of a storage bucket. A lot of other things on this site do not. We write down first how akua will be, and then we build it. So every page says how far it is:

- **tried**: It ran in an experiment. Nobody relies on it yet.
- **coming**: Decided, and not built yet. This page shows how it will be.
- **open question**: A proposal. Nobody has decided this yet.
- **idea**: Thought through. Nobody has built it yet.

[Everything that works today](https://robinbraemer.github.io/akua-cloud/status/what-works.md)

## Who are you today?

Four ways into the same pages. Many people are several of these at once.

### I build apps

You write a few files and send them off. On which machine they run, you never have to know.

- [One command, one app online](https://robinbraemer.github.io/akua-cloud/stories/first-app.md)
- [Which parts of Workers work](https://robinbraemer.github.io/akua-cloud/reference/workers.md)
- [Fifteen things to build](https://robinbraemer.github.io/akua-cloud/ideas.md)

### I run the cloud for others

You decide where things run, who may do what, and what happens when something breaks.

- [Who may do what](https://robinbraemer.github.io/akua-cloud/shape/who-may-do-what.md) [coming]
- [Work on machines from code](https://robinbraemer.github.io/akua-cloud/shape/servers-from-code.md) [coming]
- [Add a machine](https://robinbraemer.github.io/akua-cloud/stories/add-a-machine.md)

### I sell software

Your app goes into the cloud of your customer. You do not know their machines, and you do not have to.

- [One app, two clouds](https://robinbraemer.github.io/akua-cloud/how-it-works/containers.md) [coming]
- [akua inside your own program](https://robinbraemer.github.io/akua-cloud/build/ship-akua.md) [tried]
- [A customer without internet](https://robinbraemer.github.io/akua-cloud/stories/without-internet.md) [coming]
- [What the license lets you do](https://robinbraemer.github.io/akua-cloud/decisions/license.md)

### I want my own cloud

Your machines, your data, your rules. This app yes, and how it runs is up to you.

- [See a machine die](https://robinbraemer.github.io/akua-cloud/stories/a-machine-dies.md)
- [One look tells you everything](https://robinbraemer.github.io/akua-cloud/stories/at-a-glance.md)
- [My rules, as a program](https://robinbraemer.github.io/akua-cloud/stories/my-rules.md) [coming]

## Go on, pull the plug.

While orders kept coming in, we took one of two machines away: network off, programs killed, machine switched off. No confirmed order was missing. [How it feels when that happens on a Friday evening](https://robinbraemer.github.io/akua-cloud/stories/a-machine-dies.md)

> Picture: The Akua shark swims off with the power cord of a small computer, which is dark now. The app that ran there, orders, carries on at the machine next to it. 4,563 orders confirmed, 0 missing afterwards, longest pause 6.2 seconds: one run, two virtual machines.

## A small base. The rest is apps.

At the bottom are a few things that rarely change: run code, keep data, connect machines. On top are the apps you use. And in the middle are the apps that decide how your cloud behaves. You will be able to change those too. [How it works](https://robinbraemer.github.io/akua-cloud/how-it-works.md)

> Picture: Three layers. At the bottom a few primitives: run code, keep data, connect machines. On top the apps people use: a shop, a team chat, orders. These are only examples. In between are the apps that manage the cloud itself. One of them, releases, ran in an experiment. Access and scaling are dashed, because they are still coming.

## Build your own ...

Big cloud products look like magic from outside. Most of them are a mix of the same three patterns. [Fifteen ideas, and what is hard about each](https://robinbraemer.github.io/akua-cloud/ideas.md)
