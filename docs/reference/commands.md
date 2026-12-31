# Commands

There are five, and `akua` alone. "Your machine" is the one you type on, the one with the key.

| Command | Where | What it does |
| --- | --- | --- |
| [`akua`](#akua) | your machine | Shows how your cloud is |
| [`akua up`](#akua-up) | a Mac | Starts the cloud on this Mac |
| [`sudo akua up …`](#akua-up) | a Linux machine | Makes it part of a cloud |
| [`akua down`](#akua-down) | a Mac | Stops the cloud, keeps the data |
| [`akua deploy`](#akua-deploy) | your machine | Brings an app online |
| [`akua open`](#akua-open) | your machine | Opens an app through an encrypted connection |
| [`akua invite`](#akua-invite) | your machine | Prints the command for one more machine |

Every command takes `--help`. `akua --version` prints the version. The program speaks German for now, the names of commands and options are English.

**Exit codes:** `0` it worked, `1` it did not and the reason is on standard error, `2` a wrong option.

## `akua`

```sh
akua            # what is running, whether a machine can fail, what to do next
akua --json     # the same for programs and agents
```

It asks whichever machine of the cloud answers first.

| In the JSON | Meaning |
| --- | --- |
| `state` | `no-cloud`, `no-server-answers`, `no-app`, `app-starting` or `app-running` |
| `summary` | The first line of the text |
| `apps` | The names of the apps |
| `may_lose_a_server` | `true` if one machine may fail right now |
| `servers` | For each machine `name`, `id`, `state` (`running`, `starting`, `gone`) and `gone_seconds` |
| `todo` | What to do next. Each entry has a `text`, and a `command` or `null` |

The exit code is `0` in all of these states. Look at `state`.

## `akua up`

**On a Mac:** starts your cloud in the background, without root. It takes no options. Safe to repeat: what runs already is left alone.

**On Linux**, with root:

```sh
sudo AKUA_BUCKET=… S3_ENDPOINT=… AWS_ACCESS_KEY_ID=… AWS_SECRET_ACCESS_KEY=… \
  ./akua up --owner YOUR_KEY      # the first machine
sudo ./akua up INVITATION         # every other one
sudo ./akua up                    # again, for example with a newer akua
```

| Part | Meaning |
| --- | --- |
| `INVITATION` | What `akua invite` printed |
| `--owner YOUR_KEY` | The public key of your machine. `akua` prints it there while it has no cloud |

[Step by step](../guides/machines.md#set-it-up)

## `akua down`

Stops the cloud on this Mac. All data stays. On Linux use `systemctl stop akua akua-cello`.

## `akua deploy`

```sh
akua deploy [FOLDER]
```

| Part | Meaning |
| --- | --- |
| `FOLDER` | The folder of the app. Default: the one you are in |
| `--env NAME` | Deploys this environment of the wrangler file as an app `<name>-<NAME>`. [Staging](../guides/staging.md) |
| `--server ADDRESS` | The address that `akua up` printed on Linux. Only needed the first time |

A new version is rehearsed first and counts only if it starts. If it does not, nothing changes. [How](../architecture.md#a-deploy)

## `akua open`

```sh
akua open [APP]
```

| Part | Meaning |
| --- | --- |
| `APP` | Which app. Without it, the only one there is, or a list |
| `--port N` | The port on your machine. Default: `4400` |
| `--no-browser` | Only prints the address |

It runs until you stop it with Ctrl-C. While it runs, **every** app is at `http://APP.localhost:4400`, not only the one you named.

## `akua invite`

Prints the command that adds one Linux machine. It is valid for one hour and one machine. `--server ADDRESS` as with `akua deploy`. It does not work for a cloud on a Mac yet.

## Variables

| Variable | Meaning |
| --- | --- |
| `AKUA_HOME` | The folder for the key and data on your machine. Default: `~/.config/akua-cloud`. Each folder is one cloud, so with several folders you have several clouds |
| `AKUA_BUCKET` | Linux: the bucket, `s3://NAME` |
| `S3_ENDPOINT` | Linux: the address of the provider |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | Linux: an access key for only this bucket |
| `AWS_REGION` | Linux: only if your provider wants one |

## In scripts and for agents

- Use `akua --json`, not the text. The text will change, and its language too.
- `akua open` does not return. Start it once in the background: `akua open --no-browser &`. All apps are reachable through it.
- To try something without touching a cloud that is already there, set `AKUA_HOME` to an empty folder.

## Not there yet

Removing an app, taking a machine out, secrets, logs, backups and going back to an older version have no command yet. To go back, deploy the older code again.
