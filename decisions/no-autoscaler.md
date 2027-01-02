# No built-in autoscaler

Ordering machines will be an example and not a feature.

## The question

Black Friday comes, and two machines are not enough. Should akua order more by itself?

## What we chose

**akua does not order machines. An app of yours can.** It will find in the base what it needs: see the machines, add one, take one out. [coming]

It looks every minute, asks your provider for a machine when it gets busy, and gives it back when it is quiet. An example for this will come along. The limits stand in your code: never more than ten, never after midnight, never without asking me.

## Why

- **It is your money.** Something that spends it by itself should be code that you have read.
- **Every provider is different.** Hetzner, a rack in the cellar, a computer that has to be switched on. If we built it in, we would forever be adding one more.
- **"Busy" means something else for everybody.** Requests, memory, the length of a queue, or simply the calendar: you know already when Black Friday is.
- **It needs nothing special.** An app with an alarm, a list and three calls. [One question](https://robinbraemer.github.io/akua-cloud/decisions/small-base.md) decides where that belongs.

## Not to be mixed up

That akua uses the machines it has, you do not have to build. The app runs on every one of them, and a new machine takes its share of the objects by itself. This page is only about where the machines come from.

## What others do

- **Kubernetes** does not have it in its base either. There is the [Cluster Autoscaler](https://github.com/kubernetes/autoscaler/tree/master/cluster-autoscaler), and there is [Karpenter](https://karpenter.sh/docs/). Both are programs that you add, with a connection to each provider.
- **Cloudflare** has nothing to show here: you never see a machine, so there is none to order. Whoever wants that is better off there.

## What we give up

- **It is work.** Somebody has to copy the example, enter the provider, and try it before the busy day.
- **You can get it wrong.** An app that never gives machines back costs money every hour.

## Where it stands

Neither the calls nor the example exist. You can add a machine [by hand](https://robinbraemer.github.io/akua-cloud/run/machines.md), and there is no way yet to take one out for good. That has to come first.

## What would change our mind

If the example grew so large that nobody could read it any more. Then a part of it would be missing in the base. Which part, we would see then.
