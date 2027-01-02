# Three levels

**tried**: It ran in an experiment. Nobody relies on it yet.

A few primitives at the bottom, the apps people use on top, and in between the apps that decide how your cloud behaves.

Most clouds have two levels: what the provider built, and what you may put on it. How it behaves is the provider's business. You get settings, and where the settings end, you wait.

akua has a level in between, and that one is yours.

> Picture: Three layers. At the bottom a few primitives: run code, keep data, connect machines. On top the apps people use: a shop, a team chat, orders. In between are the apps that manage the cloud itself. One of them, releases, ran in an experiment. Access and scaling are dashed, because they are still coming.

| Level | What is there | Who changes it |
| --- | --- | --- |
| **On top** | What people use: the shop, the chat, the orders | Whoever wrote it |
| **In between** | What decides how your cloud behaves: how a version goes live, who may do what, when a machine is added | You |
| **At the bottom** | What everything needs: run code, keep data, connect machines, switch a version | We do, and rarely |

## The middle is made of ordinary apps

There is no special language for it, no plugins and no workflow file. An app that decides about deploys is a folder with JavaScript, like your shop. It has its own objects, it is deployed the same way, and another machine takes over when its own dies.

The only difference is what it looks after. So there is nothing new to learn, and an agent that can write your shop can write this too.

## One change, through all three levels

An agent has a new version of the shop. This is how it goes live: [coming]

1. **On top** something changes: new code for the shop.
2. **In between** your app `releases` gets it. Your code decides. Not on Fridays? First a preview, then a yes from Ana? A few lines each.
3. **At the bottom** the base rehearses the version and [switches with one write](https://robinbraemer.github.io/akua-cloud/how-it-works/deploy.md). It does not ask why.

If you want another way tomorrow, you change step 2. The shop does not notice, and you do not wait for a new akua.

## When a level breaks

| What breaks | Who notices | Why no more than that |
| --- | --- | --- |
| **An app on top** | Its own users | Its data is its own. It shares the machine with the others, and [today the process too](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#known-gaps) |
| **An app in between** | Whoever wants to change something | Visitors [never go through it](https://robinbraemer.github.io/akua-cloud/decisions/never-wait.md). The owner gets past it with their key |
| **The base on one machine** | Some visitors, for about six seconds | [Another machine takes over](https://robinbraemer.github.io/akua-cloud/how-it-works/failure.md) |

That is the reason for the order: the further down something is, the more depends on it. So as little as possible is at the bottom, and it changes the least.

## Where does something belong?

Try from the top. Can it be an app that people use? Then it is on top. Does it decide something about other apps or machines? Then it is in between. Only what an app cannot do, or what has to work while every app is broken, goes to the bottom. [Three questions for that](https://robinbraemer.github.io/akua-cloud/how-it-works.md#what-belongs-in-the-base)

## Where it stands

**The top and the bottom** work today.

**In between** there is one app so far, the door, which finds the right app for a request. It comes with akua, and you cannot change it yet.

[tried] An app that shows a preview of each new version and waits for a yes, and one that reacts to a push. Both ran in [an experiment](https://robinbraemer.github.io/akua-cloud/status.md#tried-in-experiments).

[coming] The calls that such an app needs from the base, and two apps to start from. [Who may do what](https://robinbraemer.github.io/akua-cloud/shape/who-may-do-what.md) shows them.
