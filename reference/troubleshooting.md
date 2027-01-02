# Troubleshooting

Search this page for a few words of your message. The program still speaks German, so the messages are quoted in German with their meaning. After a failed deploy nothing has changed: whatever ran before still runs.

First step for anything else: type `akua`. It says what runs and what to do.

## Building and starting

| Message | What it means | What to do |
| --- | --- | --- |
| `AKUA_CELLO nennt cello für diese Maschine` | akua was built without cello | Build with `sh scripts/build.sh`, not with `cargo build` |
| `Dieses akua wurde ohne cello gebaut` | The same, for a test build | The same |
| `command not found: akua` | Your terminal does not know the program | In the folder of the repository: `export PATH="$PWD/akua/target/release:$PATH"` |
| `Noch keine Cloud` | There is no cloud yet | On a Mac: `akua up` |
| `Deine Cloud auf diesem Rechner ist aus` | The cloud is off, for example after a restart of the Mac | `akua up`. Everything is still there |
| `Deine Cloud startet nicht` | akua ended right away | `tail ~/.config/akua-cloud/cloud/log` shows why |
| `Deine Cloud ist nach 30 Sekunden noch nicht bereit` | It takes too long | The same log |
| `Dieser Laptop steuert schon eine andere Cloud` | This folder belongs to a cloud on other machines | Give the new one a folder of its own: `AKUA_HOME=~/.config/akua-cloud-mac akua up` |
| `Hier reicht: akua up` | On a Mac there is nothing to join | `akua up` without anything else |

## Deploying

| Message | What it means | What to do |
| --- | --- | --- |
| `Hier liegt keine App` | No wrangler file in this folder | Go to the folder of the app, or name it: `akua deploy my-app`. If there is a `cloudflare.config.ts`, [write one](https://robinbraemer.github.io/akua-cloud/build/deploy.md#a-project-from-a-template) |
| `Noch keine Cloud verbunden` | akua does not know where to send it | On a Mac `akua up` first. For Linux machines `akua deploy --server ADDRESS` |
| `does not support these config keys: …` | A setting that cello does not know | Remove those lines. [Which ones, and why](https://robinbraemer.github.io/akua-cloud/build/deploy.md#settings-to-take-out-first) |
| `does not support these migration keys: new_classes` | Only SQLite objects exist here | Write `new_sqlite_classes` |
| `config sets no_bundle with define` (or `rules`) | These need a build | Add a `package.json` and `bun add -d wrangler` |
| ``config `version_metadata` `id` must be a non-empty string`` | The usual form is not supported | Remove `version_metadata` |
| `has no service` for `ai` or `send_email` | There is no model and no mail server here | [Workers features](https://robinbraemer.github.io/akua-cloud/reference/workers.md#bindings) |
| `muss erst gebaut werden` | TypeScript, or an import of another file | `bun add -d wrangler` in the project. It also needs a `package.json` |
| `wrangler fehlt im Projekt` | There is a `package.json`, but no wrangler | `bun add -d wrangler` |
| `Die App lässt sich nicht bauen` | wrangler could not build it | Its own message follows, at the end of a long text |
| `command not found` inside of it, for example `esbuild` | The `build` command does not find the tools of the project | [One more word in front](https://robinbraemer.github.io/akua-cloud/build/deploy.md#a-build-command-of-your-own) |
| `Der Name "…" geht nicht` | Only `a` to `z`, digits and `-` | Change `name` |
| `predecessor recovery in progress` | cello has just crashed and is putting its data in order. Your other apps are still there | Try again in a few seconds |
| `Die neue Version startet nicht` | Your code fails while loading | The reason follows, mostly a typing mistake or an error outside of a function |
| `load carried script "…"` | A service your app binds to is not there | Deploy that service first |
| `In der wrangler-Datei fehlt "env"` | This environment is not in the file | Add it. [Staging](https://robinbraemer.github.io/akua-cloud/build/staging.md) |
| `ist versteckt und würde öffentlich` | A hidden file in the folder for static files | Move it out |
| `Die App ist mit … MB zu groß` | More than 64 MB | Move large files to an R2 binding |
| `Dieser Server startet noch` | cello is not ready yet | Try again in a few seconds |

## Opening an app

| What you see | What it means | What to do |
| --- | --- | --- |
| `Port 4400 ist belegt` | Another program uses it, maybe an `akua open` in another window | One `akua open` shows all apps. Or `akua open --port 4401` |
| `… gibt es hier nicht. Es gibt: …` | No app with this name | Take one from the list |
| A page `Diese App gibt es nicht` | The same, in the browser | Take one from the list |
| `Connection refused` from curl | `akua open` is not running | Start it, and keep it running |
| `Not found`, but the file is there | A static file | [One line of code](https://robinbraemer.github.io/akua-cloud/build/deploy.md#static-files) |
| `Von einer fremden Seite geht das nicht` | Another website or a development server, such as `localhost:5173`, calls your app. The door refuses this, to protect your private apps | Serve the page from an app in the same cloud |
| `Diese Adresse gibt es hier nicht` | The name does not end in `localhost` | Use `http://APP.localhost:4400` |
| `Worker failed: …` with status 500 | Your code threw an error | The text says which. [Logs](https://robinbraemer.github.io/akua-cloud/build/logs.md) |
| `egress policy refused …` in your code | Apps cannot reach private addresses or the machine they run on | Bind to another app with `services` instead of calling its address |
| Nothing from `console.log` | On a Mac the log leaves it out | [Switch it on](https://robinbraemer.github.io/akua-cloud/build/logs.md#on-a-mac) |

## Several machines

Most of these come from the code of akua. We have not provoked every one.

| Message | What it means | What to do |
| --- | --- | --- |
| `Kein Server antwortet`, `Der Server antwortet nicht`, `Der Server nimmt die Verbindung nicht an` | Your machine reaches none of them | Are they on? Is UDP 7443 open? There: `systemctl status akua akua-cello` |
| `akua up braucht root` | On Linux it sets up services | `sudo ./akua up …` |
| `AKUA_BUCKET fehlt` (or another name) | A detail of the bucket is missing | [Set it up](https://robinbraemer.github.io/akua-cloud/run/machines.md#set-it-up). With `sudo`, write the details behind `sudo` |
| `Der Speicher antwortet nicht, wie er soll` | Wrong address or key, or the bucket cannot [write conditionally](https://cello.ryuzcorp.com/guides/storage) | The answer of the provider follows |
| `Es fehlt eine Einladung` | This machine belongs to no cloud yet | `akua invite` on your machine |
| `Diese Einladung ist abgelaufen`, `… wurde schon benutzt`, `… gibt es nicht` | An invitation is good for one hour and one machine | `akua invite` again |
| `Einen Server dazunehmen, das kommt als Nächstes` | A cloud on a Mac cannot grow yet | [Start one on Linux](https://robinbraemer.github.io/akua-cloud/run/machines.md) |
| `Dieser Server gehört schon zu einer anderen Cloud` | It has joined another one before | Use a fresh machine |
| `Hier laufen schon Apps mit einem anderen Speicher` | You cannot change the bucket | Use the first one |
| `Diese Cloud kennt dich nicht`, `Das darf dieser Schlüssel nicht` | Your key is not that of the owner | Set `AKUA_HOME` to the folder in which you set up this cloud |
| A machine stays in `startet` | cello does not start there | `journalctl -u akua-cello` on that machine, most often the bucket or a full disk |

## After a failure

| Message | What it means | What to do |
| --- | --- | --- |
| `… wartet auf …. Dort kann Bestätigtes liegen, das es sonst nirgends gibt` | All machines were off. One is back and does not start yet, because the disk of the other may hold the newest confirmed writes | Switch the other one on, then it goes on at once. If you cannot, do nothing: after five minutes this one starts alone |
| `Vor … aufgegeben: Was … vor dem Ausfall zuletzt bestätigt hat, kann fehlen` | It did start alone. The last writes before the failure may be missing | Check what came in just before. The message goes away after seven days |
| `… öffnet nicht, weil dort sonst Bestätigtes fehlen würde` | One object stays closed: no sound copy of a confirmed write of it is in reach | Switch on every machine that may have one. The object opens at the next request |
| `Ein Objekt der App … ist zu` | There are two different copies of one of its writes, and nothing shows which one was confirmed | Decide, with the command that `akua` prints: [`akua reopen`](https://robinbraemer.github.io/akua-cloud/reference/commands.md#akua-reopen). It says first what you lose |
| `Von … weiß gerade kein Server, dass es zu ist` | The object is not closed, or its name is not complete | Copy the whole command from `akua` |
| `Das braucht ein Ja` | `akua reopen` ran in a script, where nobody can answer | Add `--yes`, if you are sure |
| `Was zuletzt auf … lief, kommt nicht zurück. Nur der Rest läuft` | Bringing back the objects of that machine fails. It is tried again and again | The reason stands below it, under `Zu tun` |
| `Der gemeinsame Speicher nimmt nichts an` | The bucket refuses writes, or does not answer | Look there, for example for a full disk or an old key. It goes on by itself |
| `… und … erreichen sich nicht` | Both run, but the line between them is broken | Open UDP 7443 on both |
| `Ob etwas Bestätigtes fehlt, konnte gerade kein Server sagen` | No machine could look into the bucket | Try again. If it stays, look at the bucket |

The first four we have seen on real machines or in tests. For the others we read the code.

## A cloud of an older version

The version of January 1, 2027, stores its data in a new format. It does not open a cloud that an older akua has made, and nothing converts one yet. **Nothing is lost:** the new version leaves the data alone, and the old one opens it again. We tried both on a Mac, not yet on Linux.

| Where | What you see |
| --- | --- |
| Mac | `akua up` says `Deine Cloud ist nach 30 Sekunden noch nicht bereit`, and names the log. After that `akua` says `Kein Server antwortet`. It goes on trying until you type `akua down` |
| Linux | `akua up` says `cello startet nicht` after a minute, and names `journalctl -u akua -u akua-cello` |
| In that log | `the data in this bucket has format 2, this cello reads only format 3` |

You have two ways:

- **Keep the old cloud.** Use the akua you had. If you no longer have it, build the last version with the old format: `git checkout 48de794 && sh scripts/build.sh`. Then run its `akua up`.
- **Start a new one, and deploy your apps again.** On a Mac, give it a folder of its own: `AKUA_HOME=~/.config/akua-cloud-2 akua up`. On Linux it needs fresh machines and an empty bucket. The data of the old cloud does not come along. If you need it, start the old cloud once more and let your apps give it out.

## The disk is full

Nothing is confirmed while it is full. Free some space and the cloud returns by itself, with everything that was confirmed. We tried this on a Mac.
