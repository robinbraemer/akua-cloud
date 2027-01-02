# A hospital with no line to the outside

**coming**: Decided, and not built yet. This page shows how it will be.

The software comes on a stick. One command, three machines, and half a year later the update takes the same way. Nothing ever leaves the house.

Tom looks after the computers of a hospital. Its network ends at the front door, on purpose. The wards want a new app that shows which beds are free. The company that makes it has never been in the building, and it will not get in through a cable either.

### Tuesday, 9:00: The mail brings a stick

On it is one file, `beds`. On the letter next to it is its fingerprint. Tom compares them before he does anything else.

```console
$ sha256sum beds
9f2c41…e07a  beds
```

The ward sees (whiteboard):

Free beds: 3

crossed out, 2, crossed out

### 9:10: One command

```console
$ sudo ./beds install
✓ Beds is running on this machine.

To do:
  Add two more machines, so that one may fail.
    ./beds invite
```

It did not ask for an account, and it did not try to reach anybody. Tom knows, because his firewall would have told him.

### 9:20: Two more machines

The same stick goes into the next machine, and into the one after that.

```console
$ sudo ./beds join INVITATION
✓ This machine belongs to Beds. There are now 3.
  One may fail.
```

Nothing else had to be set up first: no database, no storage, no cluster.

### 10:00: It has a name in the house

Tom gives it a name and a certificate, both from the hospital itself. Every browser in the house can open it, and none outside.

The ward sees (beds.hospital):

**Ward 4**

Free beds: 2

### A night in November: A power supply burns out

One machine is gone. Tom sleeps. In the morning he reads it and puts in a new one.

```console
$ ./beds status
One machine is gone. Beds goes on.
Another one may not fail now.
```

The ward sees (beds.hospital):

A few seconds of waiting, then

Free beds: 1

### March: The next stick

A new version, on the same way. Beds shows what is different and waits. Not Tom says yes, but Mira, who is responsible for the wards, with her finger.

```console
$ sudo ./beds install
Version 2 is ready. It is not live yet.

  New       Rooms that are being cleaned
  Wants     nothing it does not already have
  Runtime   newer, with security fixes

Waiting for a yes from: Mira
```

The ward sees (beds.hospital):

Free beds: 2

**New: 1 is being cleaned**

### A week later: Something is odd

The company cannot look in. So Tom asks Beds for a report, reads it, and sees that no patient is in it. Then he takes it out of the house himself.

```console
$ ./beds report
✓ report.txt. Have a look before you pass it on.
```

> Picture: Three steps. One file comes on a stick. One command starts the app on a machine in the house. Others join, one may fail, and nothing leaves the house. All of this is planned.

## Why one file is enough

Most software for such places brings a whole warehouse along: images, a registry to keep them in, a cluster to run them on. An app for akua is a script, and the runtime for it is inside akua. So the file on the stick is the app and the cloud at once.

And there is nothing to switch off. akua has no server of ours that it wants to talk to. A house without internet is not a special edition, it is the same program.

## Done when

- [ ] **One file and one command, without internet, and the app is running.** This part ran in an experiment, on a Mac and on a Linux machine. [tried]
- [ ] **Nothing tries to leave the house.** Two Linux machines that could only reach each other: not one packet to the outside, in two runs. [tried]
- [ ] **An update takes the same way, and all data is still there.** Also in the experiment. A broken one leaves the old one running. [tried]
- [ ] **Three machines, one may fail, and nothing else has to be set up.** Today a storage bucket has to stand in the house, and that machine must not fail. [coming]
- [ ] **Every browser in the house opens it by name, with HTTPS.** [coming]
- [ ] **Somebody in the house says yes to a new version, and sees what it wants.** [coming]
- [ ] **A report that a person can read before it leaves.** Nobody has decided yet what is in it. [coming]

## What this does not promise

Nobody carries security fixes into the house except people with a stick. If the stick stays in the drawer, the holes stay open. And an app that needs something from outside, a map or an AI in somebody else's cloud, does not get it here.

What works today, line by line: [what needs the internet](https://robinbraemer.github.io/akua-cloud/run/without-internet.md). For the company that makes Beds: [akua inside your own program](https://robinbraemer.github.io/akua-cloud/build/ship-akua.md).
