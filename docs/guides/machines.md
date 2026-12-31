# Several machines

With two machines, one of them may fail and your apps go on.

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="../images/machines-narrow-dark.svg">
  <source media="(max-width: 600px)" srcset="../images/machines-narrow.svg">
  <source media="(prefers-color-scheme: dark)" srcset="../images/machines-dark.svg">
  <img width="100%" src="../images/machines.svg" alt="One machine is a cloud. Others join and do the same work. One goes, and the cloud stays.">
</picture>
</p>

For now this is a cloud of its own. It does not take over what you started on a Mac. Doing without the bucket, and growing from any machine, is the [next step](../status.md#roadmap).

## What you need

- **Linux machines** with systemd and root. We test on ARM (arm64). x86-64 should build the same way, but nobody has tried it yet.
- **UDP port 7443** open between them, and from the machine you type on. No other port.
- **A bucket that can write conditionally**, with an access key for only this bucket. Amazon S3 and Cloudflare R2 can. [Backblaze B2, Hetzner and DigitalOcean Spaces cannot](https://cello.ryuzcorp.com/guides/storage), and akua refuses them. We tested with a small S3 server of our own, not with a real provider yet. **The bucket is not encrypted**, see [security](../security.md#known-gaps).
- **A clock that is about right** on each of them, for example with `systemd-timesyncd` or `chrony`. Alarms and invitations go by it. In [our tests](../status.md#measurements) a clock that was 6 seconds ahead did no harm to the data.
- **akua on each of them.** Build it on one with `sh scripts/build.sh` and copy `akua/target/release/akua` to the others.

## Set it up

**1. On your machine, ask for the first command.** Each `AKUA_HOME` steers one cloud. Give this one a folder of its own, and set it in every terminal in which you mean it:

```sh
export AKUA_HOME=~/.config/akua-cloud-machines
akua
```

It prints a command that already contains your public key.

**2. On the first machine of the cloud**, run it with the details of your bucket:

```sh
sudo AKUA_BUCKET=s3://my-bucket S3_ENDPOINT=https://… \
  AWS_ACCESS_KEY_ID=… AWS_SECRET_ACCESS_KEY=… \
  ./akua up --owner YOUR_KEY
```

It checks the bucket, sets up two systemd services and prints its address. If your provider wants a region, add `AWS_REGION=…`.

**3. On your machine**, deploy with that address. You need it only this once:

```sh
akua deploy --server ADDRESS
```

**4. Add another machine.** `akua invite` prints a command for it. The invitation is valid for one hour and for one machine.

```sh
akua invite                    # your machine
sudo ./akua up INVITATION      # the new one
```

The new machine takes its share of the objects by itself.

**5. Switch one off.** Leave `akua open` running, stop one machine and reload the page. It pauses for about six seconds and goes on with all data. `akua` says which machine is gone. Switch it on again and it joins by itself.

## When a machine fails

| What happens | What you do |
| --- | --- |
| **One of two fails** | Nothing, or repair it. The other one continues. While it is alone, nothing else may fail, and `akua` says so |
| **It comes back** | Nothing. It joins again |
| **All fail at the same moment** | Switch **all** of them on again. The first one waits up to five minutes for the others, because the newest confirmed writes may only be on their disks. If one does not return in time, the rest starts without it. Then [writes can be missing](../status.md#known-limits), and `akua` says so |
| **The data on one disk gets damaged** | Nothing. What is damaged comes from the other machine or the bucket. Replace the disk soon |
| **An object is closed** | `akua` names it and says what to do. [What that means](../troubleshooting.md#after-a-failure) |

## Take a machine out for good

There is no command yet. Switch it off, and it stays in the list as gone.

**That does not shut it out.** It is still a member, and it still has the keys that open everything. New keys for the bucket do not change that, because the other machines go on trusting it.

- **You still have it and it goes to somebody else:** erase its disk first.
- **It was lost, stolen or broken into, or you do not trust it any more:** start a new cloud with a new bucket and fresh machines, and deploy your apps again. Take away the old keys at your provider. No command moves the data yet.

`akua host remove` is [planned](../status.md#roadmap).

## About the bucket

The machines agree with each other through the bucket, so it matters more than any single machine.

- **If it is out of reach** for longer than about five seconds, the apps stop and start again when it is back. Nothing confirmed was lost in our tests, but visitors notice.
- **Never delete or change files in it by hand**, and set no rules that delete old files.
- **You cannot move to another bucket** once apps are online.
- **It costs a little even when idle.** cello writes about once a second to say that it is alive. At [the prices of R2](https://developers.cloudflare.com/r2/pricing/) that is about 13 dollars a month per machine, before the free allowance. This is calculated from counted requests, not taken from a bill.
