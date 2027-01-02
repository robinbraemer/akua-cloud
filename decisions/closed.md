# Closed until you open it

A new app has no public address. Opening it is a step of its own.

## The question

You have deployed an app. Who may see it?

## What we chose

**Nobody but you.** A new app has no public address, and deploying does not give it one. You see it with `akua open`, through your own key.

**Opening will be a rule, not a switch in the app.** "Everybody may open shop.example.com" is one such rule. "Only my team" is another. No rule means no. [coming]

These rules stand at the door, not in the app. So whoever may only deploy an app cannot open it by the way.

## Why

- **Forgetting is harmless.** If open is the normal case, every forgotten app is a hole. If closed is the normal case, a forgotten app is just an app that nobody sees.
- **Most apps are for few people.** An internal tool, a try, something an agent built in an hour. None of them needs the internet.
- **You can deploy without fear.** An agent may put ten apps online, and not one is on the internet.

## What others do

- **Google Cloud Run** asks for a login [by default](https://docs.cloud.google.com/run/docs/authenticating/overview), with every request.
- **Cloudflare** gives a Worker a `workers.dev` address that is [public when it is enabled](https://developers.cloudflare.com/workers/configuration/routing/workers-dev/). With Access you can put a login in front of it.

On this one we follow Google, and it is one of the few places where we do not do it like Cloudflare. Your code does not notice.

## What we give up

**The first "look what I made" takes longer.** With others you send a link after a minute. Here you have to decide first who may see it. Today it is even worse: there is [no way in from outside](https://robinbraemer.github.io/akua-cloud/status.md#roadmap) at all yet.

## What does not protect you

Closed means: closed for the network. [Every user and program on the same machine](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#what-is-reachable) can reach the apps there. And two apps in the same cloud can bind to each other without asking the door.

## What would change our mind

About the default: nothing. The step to open an app may become as short as we can make it.
