# What needs the internet

A hospital, a factory, a ship. What works there without any line to the outside, what does not yet, and what you have to do yourself.

**Running akua needs no internet.** It is one file with everything in it. It asks no server of ours for anything: no license, no account, no usage data, no search for updates. Machines find each other by the addresses you gave them, without a directory from outside.

We checked that on two Linux machines that could only reach each other. Setting up, deploying, adding the second machine and going on without it all worked, and not one packet tried to leave the house.

**Building akua does.** There is [no download yet](https://robinbraemer.github.io/akua-cloud/start/getting-started.md#1-build-it), so somebody builds it once, on a computer that is online, for the same kind of machine.

## One by one

| | Today | Later |
| --- | --- | --- |
| **Set up one machine** | Works. On a Mac nothing is needed. On Linux you say that the data goes [into a file](https://robinbraemer.github.io/akua-cloud/build/ship-akua.md#on-linux) | Linux asks for nothing either [coming] |
| **Deploy** | Works, if the app is already built. With a `package.json`, akua builds it with your wrangler, so do that where the packages are | |
| **Run** | Works. An app that calls something outside gets an error, like everywhere | |
| **A second machine** | Works, with [a bucket in the house](#several-machines-in-the-house) | The machines keep the data themselves [coming] |
| **The right time** | Works. [A clock in the house](#the-time) is still a good idea | |
| **A domain and HTTPS** | akua has neither. Put a door of your own in front, with a name and a certificate from the house | A door that takes a certificate you bring [open question] |
| **Your finger for dangerous steps** | There is none, a key in a file may do everything | A chip in the computer or a key on a ring. Neither has to ask anybody [coming] |
| **Containers** | akua starts none | The image has to be brought along, in the same file or in a registry in the house. How, is not decided [open question] |
| **Updates** | You carry the new file in and run it. Nobody tells you that there is one | The same, and with a yes from somebody in the house [coming] |
| **License keys** | There are none | If there ever are, one has to work without asking us [open question] |
| **A second copy** | [Stop, copy, start](https://robinbraemer.github.io/akua-cloud/run/backup.md) on a Mac. On Linux we have not tried it | An encrypted copy to a place you choose, also in the house [coming] |
| **Help from the maker** | Nobody can look in from outside. You send a file with the message | A report that you can read before it leaves the house [open question] |

## Several machines in the house

With several Linux machines akua keeps its data in a storage bucket. That does not have to be one at Amazon or Cloudflare. It can be a program in the house that speaks the same language and can [write conditionally](https://robinbraemer.github.io/akua-cloud/run/machines.md#what-you-need). We use [versitygw](https://github.com/versity/versitygw), which is also one file.

```sh
sudo AKUA_BUCKET=s3://kasse S3_ENDPOINT=http://storage.house:7070 \
  AWS_REGION=us-east-1 AWS_ACCESS_KEY_ID=… AWS_SECRET_ACCESS_KEY=… \
  ./akua up --owner YOUR_KEY
```

**Know what that means.** The machine with the bucket is now the one that must not fail. If it is out of reach, all your apps stop. In our test it stood on the first of two machines: the second one may go, the first one may not. We are building storage that lives on all machines, so that there is no such machine any more. Until it is there, two machines without internet protect you less than two machines with a bucket at a provider.

Between the machines only UDP port 7443 has to be open, and to the bucket its own port.

A machine needs an address in some network, even if nothing else is there. We pulled the cable from a single one: its apps went on, also after a hard restart of both programs, but `akua deploy` did not get through any more.

## The time

Machines that have never seen the internet slowly get different clocks. akua does not set them. Your data does not depend on that: with one clock 6 seconds ahead [nothing went wrong](https://robinbraemer.github.io/akua-cloud/status.md#measurements). But alarms ring by the clock, and so does everything your app writes down with a time. So let one machine or a small device in the house give the time to all others, for example with `chrony`.

An invitation is valid for one hour by the clock of the cloud, so for that only the machine that gave it counts.

## What you take on

- **Security fixes only come in if somebody carries them in.** The engine that runs your JavaScript is V8, the one in Chrome, and holes in it are found all the time. As long as only your own code runs, such a hole is hard to reach. It is still there. Agree on a day, for example every month, on which a new file comes.
- **Nobody outside sees that something is wrong.** Somebody in the house has to look, or a program has to ask `akua --json`.
- **A second copy outside the house does not make itself.** If the building burns down, what counts is the disk that somebody took along.
- **You check what comes in.** Compare the fingerprint of the file with the one the maker told you on another way: `sha256sum kasse`.

## What others ask of you

All three bring a Kubernetes along or need one. It can do much more, and there is more to carry:

- **[k3s](https://docs.k3s.io/installation/airgap)**: its program, an archive with its images, and an install script, on every node. A node without a default route needs an invented one. For an update both files are replaced on every node. The images of your own app come on top.
- **[Zarf](https://docs.zarf.dev/ref/init-package/)**: its program, a first package that sets up a registry in the cluster, and a package with your app and all its images. It can bring k3s along.
- **[Replicated Embedded Cluster](https://docs.replicated.com/embedded-cluster/v3/installing-embedded-air-gap)**, made for people who sell software, so it is the closest: an installer with your name, a license file and a bundle with all images. Every update needs a new bundle.

With akua there are no images, because an app is a script. That is why one file is enough. What we lack: anything that needs a container, a finished way for several machines, and years of practice in houses like these.

How to pack your own product: [akua inside your own program](https://robinbraemer.github.io/akua-cloud/build/ship-akua.md). How it should feel one day: [a hospital with no line to the outside](https://robinbraemer.github.io/akua-cloud/stories/without-internet.md).
