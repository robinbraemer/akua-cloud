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

| | |
| --- | --- |
| UDP 7443 | Linux: how machines talk to each other and to you. The only one open to the network |
| TCP 8080 on `127.0.0.1` | Linux: the apps, for programs on that machine |
| TCP 8081 on `127.…` | Linux: cello, for its neighbours. akua carries it |
| Any free ports on `127.0.0.1` | Mac: all of the above |
| TCP 4400 on `127.0.0.1` | Your machine, while `akua open` runs. Change it with `--port` |

## Limits

| | |
| --- | --- |
| Size of an app | 64 MB compressed |
| Name of an app | 1 to 63 characters: `a` to `z`, digits and `-`, not at the beginning or end. `akua-door` is taken |
| Open work of a Durable Object | 15 minutes for each piece, then it no longer keeps the object awake |
| Idle Durable Object | leaves memory after 2 minutes |
| Replaced states in the storage | deleted after 30 days |
| An invitation | one hour, one machine |

You cannot change these. The limits of cello itself, for example for a single value or a static file, are in [its own list](../../cello/website/docs/reference/limits.md).
