# Update akua

cello travels inside akua, so there is one program to replace.

**Is your cloud from before January 1, 2027?** Then do not update it yet. The new version cannot open its data. [What you can do](https://robinbraemer.github.io/akua-cloud/reference/troubleshooting.md#a-cloud-of-an-older-version)

```sh
git pull
sh scripts/build.sh
```

**On a Mac**, run `akua up` with the new program. It stops the old version, starts the new one and keeps all data.

**On Linux**, copy the new file to one machine at a time and run it there:

```sh
sudo ./akua up
```

It restarts only what has changed. Then run `akua` on your own machine and wait until it says again that one may fail (`Ein Server darf ausfallen`), before you take the next one.

Requests wait or fail for a moment while cello restarts, and WebSockets have to reconnect. We have not measured updates under load.

Nobody tells you yet when there is a new version. cello contains V8, which regularly needs security fixes, so look now and then.
