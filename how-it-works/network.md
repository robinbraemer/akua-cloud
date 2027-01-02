# The network

How machines find each other by their keys, and why only one port is open.

Your machines may stand in different places, with different providers. Between them is the internet, which nobody should trust. So akua builds a network of its own out of one idea: **a machine is its key, not its address.**

Every machine makes a key when it starts for the first time. The private half never leaves it. Whoever connects proves who they are with it, in both directions, before a single word is said.

## A new machine joins

> Picture: Three steps. akua invite prints an invitation, good for one hour and one machine. The new machine shows it, and its key joins the list. From then on there is a line from each machine to every other one.

1. **You type `akua invite`.** A machine of your cloud makes up a secret, notes only its fingerprint, and prints it together with its own address.
2. **The new machine makes its key** and connects to that address. A stranger may do exactly one thing there: show an invitation, within five seconds.
3. **Its key joins the list.** It gets the list of all machines, the key of the owner and the access to the bucket.
4. **The others hear about it.** Machines compare their lists every second. Whoever finds a new name opens a line to it.

There is no server of ours in between, and no directory. The list is on every machine.

## One line for everything

Between two machines there is one encrypted connection, and in it as many streams as needed. Calls between objects, copies of writes, the comparing of lists: each has a stream of its own, so a large file does not hold up a small question.

It runs over QUIC, on **UDP port 7443**. That is the only port a machine opens to the network. It is built with [iroh](https://github.com/n0-computer/iroh), and we switched off its relays and directories.

## What the runtime sees

The runtime knows nothing of keys. It speaks plain HTTP with its neighbours and expects a quiet private network. So akua pretends that there is one:

1. Every machine invents an address for each neighbour, for example `127.180.4.9`. Addresses with 127 at the front never leave a computer.
2. The runtime calls that address. akua is listening there.
3. akua takes the bytes, puts them into the encrypted line to the right neighbour, and hands them to the runtime over there.

If the line is down, akua hangs up at once. The runtime then knows that it has to look elsewhere, instead of waiting for nothing.

## If something breaks

| What | What happens |
| --- | --- |
| **A line goes silent** | After five seconds it counts as dead. Every second akua tries to open a new one |
| **A machine gets a new address** | It calls the others, whose addresses it knows, and tells them. The key is the same, so nobody has to be asked |
| **All get new addresses at once** | Nobody knows any more where the others are. We only know this from our code, and there is no command for it yet |
| **Two machines run but do not reach each other** | Each goes on with its own objects. Calls from one to the other do not get through. `akua` names the two, and tells you to look at port 7443 |
| **A stranger knocks** | No invitation, no answer. The connection is closed |

## What it cannot do yet

- **Machines behind a home router.** At least one side has to be reachable, so a port has to be open today. [Planned](https://robinbraemer.github.io/akua-cloud/status.md#roadmap)
- **Shut a machine out again.** Whoever was on the list stays on it. [What that means](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#known-gaps)
- **A private network for your own programs.** This line belongs to the cloud itself. Opening one from an app is [planned](https://robinbraemer.github.io/akua-cloud/shape/servers-from-code.md#open-a-line).
