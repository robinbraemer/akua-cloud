# Files, ports and limits

## Files

| | Mac | Linux |
| --- | --- | --- |
| Key of the owner, list of machines | `~/.config/akua-cloud/key`, `servers` | on your own machine, in the same place |
| Key of the machine, what it knows | `~/.config/akua-cloud/cloud/key`, `cloud.json` | `/var/lib/akua/key`, `cloud.json` |
| Data | `~/.config/akua-cloud/cloud/` | the bucket, with working copies in `/var/lib/akua/cello` |
| Settings and secrets | `~/.config/akua-cloud/cloud/cello.env` | `/etc/akua/cello.env` |
| Programs | `~/.config/akua-cloud/cloud/programm/` | `/opt/akua/` |
| Log | `~/.config/akua-cloud/cloud/log` | `journalctl -u akua -u akua-cello` |

`AKUA_HOME` replaces `~/.config/akua-cloud`. On Linux the services are `akua` and `akua-cello`, both run as the user `akua`.

## Ports

| Port | What for |
| --- | --- |
| UDP 7443 | Linux: how machines talk to each other and to you. The only one open to the network |
| TCP 8080 on `127.0.0.1` | Linux: the apps, for programs on that machine |
| TCP 8081 on `127.…` | Linux: cello, for its neighbours. akua carries it |
| Any free ports on `127.0.0.1` | Mac: all of the above |
| TCP 4400 on `127.0.0.1` | Your machine, while `akua open` runs. Change it with `--port` |

## Limits

| What | Limit |
| --- | --- |
| Size of an app | 64 MB compressed |
| Name of an app | 1 to 63 characters: `a` to `z`, digits and `-`, not at the beginning or end. `akua-door` is taken |
| An invitation | one hour, one machine |

When objects fall asleep and old states are deleted: [what goes by itself](https://robinbraemer.github.io/akua-cloud/how-it-works.md#what-goes-by-itself). You cannot change any of these. The limits of cello itself, for example for a single value or a static file, are in [its own list](https://github.com/robinbraemer/akua-cloud/blob/main/cello/website/docs/reference/limits.md).
