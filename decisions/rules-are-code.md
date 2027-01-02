# Rules are a program

**coming**: Decided, and not built yet. This page shows how it will be.

There is no list of rights in the base. An app of yours decides, and you can change it.

## The question

Who may deploy? Usually a system has roles for that: viewer, editor, admin. You tick boxes. And then somebody says "yes, but not on Fridays".

## What we chose

**A rule is a line of code in an app of yours.** The app is asked who wants what, and says yes or no.

> Picture: Three steps. The agent types akua deploy. Your app releases looks at the calendar and says no, because it is Friday. The shop stays the way it was. All of this is planned.

The base knows only keys. It proves who is asking, and it holds four things that no app can loosen. [Which four, and the code](https://robinbraemer.github.io/akua-cloud/shape/who-may-do-what.md)

People, groups and roles come as an app to start from. If ticking boxes is enough for you, you will never see the code.

## Why

- **Rules are always special.** Not on Fridays. Only with two yeses. The agent may, but only what the tests have passed. A list grows with every one of these, until it is a bad programming language.
- **A program can be tested.** Ask it: may the agent do this on a Friday? You see the answer before it matters.
- **It can wait.** An app can send you a message and go on tomorrow, when you have said yes. A list cannot.

## What others do

- **Kubernetes** has [roles that add up](https://kubernetes.io/docs/reference/access-authn-authz/rbac/): there are only permissions, and no "except". For everything else you can hang in a program of your own. If that program is broken, it can [block its own repair](https://kubernetes.io/docs/concepts/cluster-administration/admission-webhooks-good-practices/#avoid-dependency-loops).
- **Cloudflare** has [rules that you fill in](https://developers.cloudflare.com/cloudflare-one/access-controls/policies/): who, from where, with which address.

We learned from the first. In akua the base never asks an app and waits for it. Whoever wants something goes to the app, and the app then tells the base.

## What we give up

- **You cannot read at a glance who may do what.** A list shows it. With a program you have to ask it. So the app we provide will have a page that answers exactly this.
- **A mistake in a rule is a mistake in code.** It can allow too much. That is why the four fixed things are not in the app.
- **If the app is broken, only the owner can deploy** until it is repaired.

## What would change our mind

If almost everybody left the finished app as it is. Then code would have been the wrong answer, and a small list the right one.
