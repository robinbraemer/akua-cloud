# Operations

What you do once your cloud runs. Mostly: nothing.

Type `akua` on your own machine to see how it is. It asks whichever machine of the cloud answers first.

```sh
akua            # what runs, may a server fail, what is there to do
akua --json     # the same for programs and agents
```

The JSON has `state`, `summary`, `apps`, `may_lose_a_server`, `servers` and `todo`. Each entry in `todo` has a text and, where there is one, the command. `state` is one of `no-cloud`, `no-server-answers`, `no-app`, `app-starting`, `app-running`.

## Commands

"Your machine" is the one you type on, the one with the key.

| Command | Where | What it does |
| --- | --- | --- |
| `akua` | your machine | Shows the state |
| `akua up` | Mac | Starts the cloud on this Mac |
| `akua down` | Mac | Stops it, keeps the data |
| `sudo akua up …` | a Linux machine | Makes it part of the cloud. Safe to repeat |
| `akua deploy [--env NAME] [FOLDER]` | your machine | Brings an app online |
| `akua open [APP] [--port N] [--no-browser]` | your machine | Opens an app through an encrypted connection |
| `akua invite` | your machine | Prints the command for one more machine |

`AKUA_HOME` chooses the folder for keys and data on your machine. The default is `~/.config/akua-cloud`.

## Machines

**Add one:** `akua invite` on yours, then `sudo ./akua up INVITATION` on the new one. It takes its share of the objects by itself.

**Lose one:** do nothing, or repair it. With two machines, the other one continues after about six seconds. When the lost one returns, it joins again. While only one is left, nothing else may fail. `akua` says so.

**Lose all at once:** when machines come back, everything in the bucket is there. One gap is known: if two of them go down in the same moment and only one returns, the last writes before that, about two seconds, can be missing. They were on the two disks but not yet in the bucket.

**Take one out for good:** there is no command yet, it is one of the [next steps](status.md#roadmap). Switch it off, and it stays in the list as gone. It still knows the keys of your bucket, so replace them at your provider and give every remaining machine the new ones:

```sh
sudo AKUA_BUCKET=… S3_ENDPOINT=… \
  AWS_ACCESS_KEY_ID=… AWS_SECRET_ACCESS_KEY=… \
  ./akua up
```

**Change the bucket:** not possible yet once apps are online.

**Remove an app:** there is no command yet either.

## Updates

Run the new `akua` on each machine with `sudo ./akua up`, one after another. It restarts only what has changed. Wait until `akua` says again that a machine may fail before you take the next one. Requests wait or fail for a moment and WebSockets reconnect while cello restarts. We have not measured updates under load yet, and updates that run by themselves are planned.

On the Mac, run `akua up` with the new program.

## What goes by itself

- **Old states go after 30 days.** Whenever an object moves or its machine restarts, it begins a new set of files in the storage. The old set stays for 30 days. Then the machine that owns the object deletes it, and only after it has checked that the new one is complete. The last one before always stays. This keeps the storage from growing without end. It is not an undo: there is no command that goes back to an older state yet.
- **Objects fall asleep after 2 minutes** in which nobody asks them and nothing is left to do, much as on Cloudflare. What an object only keeps in a variable is gone then, what it stored stays. The next request wakes it, in about a millisecond in our measurement. WebSockets with the hibernation API stay open, and alarms ring.
- **An object with open work stays awake:** a `waitUntil()`, a timer, a `fetch()`, a call to somebody else. Each keeps it awake for at most 15 minutes from its own start. For anything longer, or anything that comes back, use an alarm. If work ends because its object had to leave memory, the log says so.

You set none of this. The rules come with the program, also for a cloud you already have: on the Mac when it starts next, on Linux with the next `sudo ./akua up`.

## The bucket

This chapter is about clouds of several Linux machines, and only for now: the [next step](status.md#roadmap) is that the machines keep everything themselves. Until then they agree through the bucket, so it matters more than any single machine.

- **If it is out of reach** for longer than about five seconds, the apps stop and start again when it is back. In our tests nothing confirmed was lost, but visitors notice. Riding this out is planned.
- **Never delete or change files in it by hand**, and set no rules that delete old files.
- **There is no backup yet.** Turn on versioning at your provider if it has it, or copy the bucket regularly.
- **It costs a little even when idle.** cello writes about once a second to say that it is alive. We counted 1.07 writes and 0.42 reads per second and machine. At [the prices of R2](https://developers.cloudflare.com/r2/pricing/) that is about 13 dollars a month per machine, before the free allowance. This is calculated, not taken from a bill.

## When something is wrong

| What you see | Where to look |
| --- | --- |
| No machine answers | Is it on? Is UDP 7443 open? On that machine: `systemctl status akua akua-cello` |
| A machine stays in "starting" | `journalctl -u akua-cello` there, most often the bucket or a full disk |
| `akua up` complains about the bucket | Address, keys, and whether the bucket can [write conditionally](https://cello.ryuzcorp.com/guides/storage) |
| A deploy is refused | The reason is in the message. Nothing has changed, the old version runs |
| `akua up` on the Mac does not start | `tail ~/.config/akua-cloud/cloud/log` |
| Port 4400 is taken | `akua open --port 4401` |

A full disk was tested on the Mac: nothing is confirmed while it is full, and the cloud returns by itself once there is space, with everything that was confirmed.

## Where things are

| | Mac | Linux |
| --- | --- | --- |
| Key and list of servers | `~/.config/akua-cloud/key`, `servers` | `/var/lib/akua/key`, `cloud.json` |
| Data | `~/.config/akua-cloud/cloud/` | the bucket, with working copies in `/var/lib/akua/cello` |
| Settings with the keys of the bucket | none | `/etc/akua/cello.env` |
| Programs | `~/.config/akua-cloud/cloud/programm/` | `/opt/akua/` |
| Log | `~/.config/akua-cloud/cloud/log` | `journalctl -u akua -u akua-cello` |

Keep a copy of your key (`~/.config/akua-cloud/key`). It is the only one that may command your cloud, and there is no second way in yet.
