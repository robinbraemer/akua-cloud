# What leaves is encrypted

**coming**: Decided, and not built yet. This page shows how it will be.

Only akua has the key, and not the runtime that executes your code.

## The question

A copy of your data lies outside, at a provider. Today they can read it: the orders, the passwords of your apps, the code. We looked, and it is all there in plain text. Who should be able to?

## What we chose

**Nobody but you. Everything that leaves your machines is encrypted before it goes, by akua.**

1. The runtime hands a file to akua, on the same machine.
2. akua encrypts it, in small pieces, with a key that only fits this one file.
3. Only then does it leave.

The runtime never sees the key. It does not even know the way to the storage.

**The key can be changed.** New files get the new one, old files stay readable. When a machine is lost, that is what you do.

**Paper opens everything.** There will be a rescue key that you print, and your laptop gets one too. If both are lost and no machine is left, the data is gone. We cannot help then either. That is not a gap, it is the promise.

## Why not in the runtime?

That would be easier. But the runtime executes the code of others, and a key in the same memory is a key that can be stolen. The same reason as for [two programs](https://robinbraemer.github.io/akua-cloud/decisions/two-programs.md).

## Why not in your app?

Because then every app would have to do it, and one would forget. And the names of your tables would still be readable.

## What others do

- **Cloudflare** [encrypts the data of objects](https://developers.cloudflare.com/durable-objects/reference/data-security/) and manages the keys itself.
- **Google** [encrypts everything too](https://docs.cloud.google.com/docs/security/encryption/default-encryption), and owns the keys by default. You may bring your own.

This protects against somebody who carries off a disk. It does not protect against the provider, because the provider has the key. That is our difference, and it is only possible because akua runs on your machines.

## What we give up

- **A provider can no longer hand large files directly to your visitors,** because it sees only noise. They come from your machines, or you decide that these files are public.
- **Names and sizes stay visible,** for example the name of an app. The content does not.
- **Somebody who may write there can still delete, or put back an old file.** Encryption does not help against that, only a second copy elsewhere.
- **On your own machines the data is readable** for whoever has root there. For a stolen disk, encrypt the disk.

## Where it stands

[tried] In an experiment a layer like this stood between the runtime and its storage. Damaged, shortened or swapped files were refused. Writing took about as long as before, except in the first run, which was clearly slower. We do not know why. Reading 1,000 times needed no decryption at all, because the data was already on the machine.

[coming] It is not in akua. Today [the bucket is readable](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#known-gaps) for whoever has access to it.

## What would change our mind

About the place of the key: nothing. About the method: every file says how it was encrypted, so that a better method can replace this one.
