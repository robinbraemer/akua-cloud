# See what your app prints

There is one log for all apps. A command for it is [planned](https://robinbraemer.github.io/akua-cloud/status.md#roadmap).

## On a Mac

The log is `~/.config/akua-cloud/cloud/log`. It starts anew with every `akua up` that starts the cloud.

By default it leaves out what apps print with `console.log`. To see that, open `~/.config/akua-cloud/cloud/cello.env`, change `RUST_LOG=warn` to

```
RUST_LOG=warn,cell_console=info
```

and start again:

```sh
akua down && akua up
tail -f ~/.config/akua-cloud/cloud/log
```

The log grows as long as the cloud runs, so change it back when you are done. That file also holds a secret of your cloud. Do not share it.

## On Linux

```sh
journalctl -u akua-cello -f     # the runtime and what your apps print
journalctl -u akua -f           # connections, invitations, deploys
```

## When an app throws

The visitor gets status 500 with the whole text of the error, also with a secret in it. It is not in the log. Catch the error in your app and print it if you want to find it later.
