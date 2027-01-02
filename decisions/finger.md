# A finger for the dangerous steps

**coming**: Decided, and not built yet. This page shows how it will be.

Why a key in a chip, why always a second way, and why paper.

## The question

Today the owner is a file on a laptop. Every program that runs there can read it, your agent too. For deploying that may be fine. For deleting everything it is not. How does the cloud know that it is really you?

## What we chose

**Everyday work needs no finger. Deleting, new owners and more rights do.**

- **The key is in the chip of your computer** and never leaves it. It signs only when your finger is on the sensor.
- **You sign this one step, and no other.** What is signed says which cloud, what, where, and until when. An old yes cannot be used again.
- **Every machine checks it by itself.** There is no central place that could be asked or tricked.
- **There is always a second way.** A second device, or a key on paper for the safe. akua will ask for it early, before you need it.

On a phone it will be a passkey in the browser. For that you need a domain of your own first, because a passkey always belongs to an address.

## Why

- **A password can be passed on, a finger has to be there.** An agent can do a lot for you. It cannot do this.
- **A window that comes rarely is read.** If everything asked for the finger, you would press without looking after two days.
- **No company in between.** It needs no account at Apple or Google and no page of ours. If we are gone, your yes still works.
- **Paper does not break.** Laptops get lost, chips die with them, and people change. Paper in a safe is old, and it works.

## What others do

- **Tailscale** has [Tailnet Lock](https://tailscale.com/docs/features/tailnet-lock): trusted devices sign who may join, and every device checks that. For the emergency there are secrets that you are told to print or lock away.
- **[age-plugin-se](https://github.com/remko/age-plugin-se)** is a small program that uses keys in the chip of a Mac from the command line. So it works without a browser.

## What we give up

- **You can lock yourself out.** Laptop gone, paper gone: then somebody with root on every machine has to name a new owner. We cannot do it for you.
- **The chip is not copied to your other devices.** Each gets a key of its own.
- **A bad program can still lie to you.** It can open a window with other words. For companies the answer will be two people on two devices.
- **Computers without such a chip** need a small key for the USB port, or fall back to a file with a password.

## Where it stands

[tried] A small program on a Mac created such a key, without a browser, a domain or an account. Without a finger the chip refused to sign. We have not yet built the step with a real finger into anything.

## What would change our mind

About the finger: if people were asked so often that they stop reading. Then the list of dangerous steps is too long, not the finger wrong.
