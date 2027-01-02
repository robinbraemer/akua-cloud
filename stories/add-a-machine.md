# Add a machine

One command where you sit, one on the new machine. It joins, takes its share, and from then on one of the two may fail.

Ana's shop runs on one machine. In a drawer lies a mini PC that nobody uses.

### 14:00: The cloud asks for it

```console
$ akua
Everything is running. If server fails, the app stops until it is back.

To do:
  Add a second machine, so that one may fail.
    akua invite
```

A visitor sees:

Order 212: a mug

**Confirmed**

### 14:01: An invitation

```console
$ akua invite
On the new machine:

  sudo akua up INVITATION

The invitation is valid for one hour and for one machine only.
```

Where it says `INVITATION`, akua prints a long secret. Nobody gets in without one.

### 14:03: On the mini PC

Linux is on it, and akua, which is one file.

```console
$ sudo akua up INVITATION
✓ This machine belongs to your cloud. It now has 2 machines.
```

It fetches the apps and takes over a part of the work. Ana does not say which part.

A visitor sees:

Order 213: coffee

**Confirmed**

### 14:04: Now one may fail

```console
$ akua
Everything is running. One machine may fail.

  App      shop
  Machine  mini-pc  running
           server   running
```

A visitor sees:

Nothing has changed

It works like this today. The program still answers in German, so the English words here are [coming].

## Every machine is the same

> Picture: One machine is a cloud. Others join and do the same work. One goes, and the cloud stays.

There is no main machine that the others obey, so there is none that you have to protect more than the rest. Each has the same program, knows every app and can answer every visitor. That is why the command is so short: there is nothing to choose.

The machines recognize each other by their keys and not by their addresses. So one of them may get a new address, and the others find it again. [How they talk to each other](https://robinbraemer.github.io/akua-cloud/how-it-works.md#links-between-machines)

## Done when

- [x] **Two commands, and the machine belongs to it.** The test does what is written here.
- [x] **Visitors notice nothing.** Pages are loaded over and over while it joins, without an error.
- [x] **Nobody joins without a valid invitation.** None, an invented one, an expired one and a used one are all refused.
- [x] **A new version is on both at once.** So is an order that came in through the other one.
- [x] **It comes back by itself after a restart.** Also with a new address.
- [ ] **A Mac can take part, and a cloud can move from the laptop to a server.** Today several machines means Linux. [coming]
- [ ] **You can take a machine out again.** See below. [coming]

## Think before you invite

**A machine that was once in your cloud cannot be shut out again today.** It gets the keys to all data. So invite only machines that you would trust with everything, [for good](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#known-gaps).

The two machines also share a storage bucket at a provider for now. If that is out of reach, both stop. We are [getting rid of it](https://robinbraemer.github.io/akua-cloud/status.md#roadmap). And as everywhere on this site: these were virtual machines on one Mac, not two computers in two houses.

To try it yourself: [several machines, step by step](https://robinbraemer.github.io/akua-cloud/run/machines.md#set-it-up).
