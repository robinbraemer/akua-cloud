# akua

One program for every machine: those of the cloud, and the one you type on. What it is for: [the README of the project](../README.md). How it works: [architecture](../docs/architecture.md).

| File | What it does |
| --- | --- |
| `src/main.rs` | The commands |
| `src/laptop.rs` | What you type: status, deploy, open, invite, reopen |
| `src/alone.rs` | A whole cloud on a Mac: starts, watches and stops cello without systemd |
| `src/setup.rs` | `akua up` on Linux: systemd, a user, the settings, cello |
| `src/server.rs` | Runs on every machine of the cloud, decides who may do what, takes deploys |
| `src/cloud.rs` | What all machines know, invitations, the encrypted links between them |
| `src/cello.rs` | Talks to the cello next to it: rehearse, activate, reload |
| `src/door.rs`, `src/door.js` | The Worker every request passes, finds the app by its name |
| `src/bundle.rs` | Packs an app |
| `src/status.rs` | Turns facts into the report for people and agents |
| `src/wire.rs` | The messages between your machine and the cloud |
| `tests/story_*.rs` | One test for each thing a person wants to do |
| `tests/stromausfall.rs` | Both machines lose power at once |

Build it with `sh scripts/build.sh` in the folder above. Messages and some comments are in German for now.
