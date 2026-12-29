# akua

One program for laptop and server. What it is for: [the README of the project](../README.md). How it works: [architecture](../docs/architecture.md).

| File | What it does |
| --- | --- |
| `src/main.rs` | The commands |
| `src/laptop.rs` | What you type on the laptop: status, deploy, open, invite |
| `src/alone.rs` | A whole cloud on a Mac: starts, watches and stops cello without systemd |
| `src/setup.rs` | `akua up` on a server: systemd, a user, the settings, cello |
| `src/server.rs` | Runs on every server, decides who may do what, takes deploys |
| `src/cloud.rs` | What all servers know, invitations, the encrypted links between servers |
| `src/cello.rs` | Talks to the cello next to it: rehearse, activate, reload |
| `src/door.rs`, `src/door.js` | The Worker every request passes, finds the app by its name |
| `src/bundle.rs` | Packs an app |
| `src/status.rs` | Turns facts into the report for people and agents |
| `src/wire.rs` | The messages between laptop and servers |
| `tests/story_*.rs` | One test for each thing a person wants to do |

Build it with `sh scripts/build.sh` in the folder above. Messages and some comments are in German for now.
