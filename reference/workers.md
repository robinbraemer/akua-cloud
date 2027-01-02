# Workers features

Which parts of Cloudflare Workers work in akua, as of December 31, 2026.

| Sign | Meaning |
| --- | --- |
| ✓ **tried** | A small app used it through akua, on one Mac. One or a few calls, not a full test |
| ○ **not tried** | [cello](https://github.com/robinbraemer/akua-cloud/blob/main/cello), the runtime inside akua, says it can do it. Nobody has tried it through akua |
| ✗ **no** | It is refused or fails |

What works on a Mac should work on several Linux machines too, because it is the same cello. There we have only tried Durable Objects, service bindings, `script_name`, WebSockets, Cron, staging and one Workflow step.

What cello does not know stops the deploy, with the name of the setting. For the finer differences of each API, see [cello's own comparison](https://github.com/robinbraemer/akua-cloud/blob/main/cello/website/docs/reference/cloudflare-compat.md).

## Handlers and entrypoints

| | | |
| --- | --- | --- |
| `fetch` | ✓ | Streamed answers too |
| `scheduled` (Cron) | ✓ | Runs in every app, also in several with the same name for their classes |
| `queue` | ✓ | |
| `WorkerEntrypoint`, `ctx.waitUntil()`, `ctx.exports` | ✓ | |
| `ctx.props` from a service binding | ✗ | Arrives empty |
| `ctx.passThroughOnException()` | ✗ | Does nothing |
| `email`, `tail` | ✗ | Accepted in your code without a word, but nothing calls them |
| Python Workers | ✗ | |

## Bindings

| In the wrangler file | | |
| --- | --- | --- |
| `durable_objects` | ✓ | SQLite, key-value storage, transactions, alarms, calls, streams, sleeping WebSockets, facets, `script_name`. With several machines, [some calls fail](https://robinbraemer.github.io/akua-cloud/status.md#known-limits) |
| `kv_namespaces` | ✓ | Also values over 1 MB. Reads are never stale |
| `r2_buckets` | ✓ | Metadata, ranges, conditions, multipart. No public or signed links |
| `d1_databases` | ✓ | `batch()`, `exec()`, `withSession()`. No `dump()`, no migrations command, no Time Travel |
| `queues` | ✓ | Delay, retries, dead letter queue. No pull consumers |
| `workflows` | ✓ | `step.do`, `step.sleep`, `step.waitForEvent`. Only in the app that declares it, no `script_name` |
| `services` | ✓ | `fetch()`, and functions that return data. No streams, functions, `Response` or `RpcTarget` in either direction. The other app has to be there first |
| `assets` | ✓ | Only through `env.ASSETS.fetch()`, not by themselves. [What to do](https://robinbraemer.github.io/akua-cloud/build/deploy.md#static-files) |
| `worker_loaders` (Dynamic Workers) | ✓ | |
| `artifacts` (Git) | ✓ | Creating and listing repositories. The address it returns is only reachable on the machine itself |
| `vars` | ✓ | Text, numbers, lists and objects. With several machines, update akua on all of them first: an older one leaves out everything but text, without a word |
| `limits` | ✓ | `cpu_ms` stops an app that takes longer |
| `version_metadata` | ✗ | cello wants `id`, `tag` and `timestamp` written in the file, so the usual form is refused |
| `ai`, `send_email` | ○ | Only with a `service` of your own that does the work |
| `containers` | ○ | Experimental, and only on a Mac with Docker so far. One image started there, another could not be stored. [Planned](https://robinbraemer.github.io/akua-cloud/status.md#roadmap) |
| `oidc_tokens`, `federated_credentials` | ○ | |
| Secrets | ✗ | No way to set them yet |
| `analytics_engine_datasets`, `browser`, `dispatch_namespaces`, `hyperdrive`, `images`, `mtls_certificates`, `pipelines`, `ratelimits`, `secrets_store_secrets`, `tail_consumers`, `vectorize`, `vpc_services` | ✗ | Refused |

`kv_namespaces`, `r2_buckets`, `d1_databases` and `queues` with the same id or name are **shared by all apps** of a cloud, as in one Cloudflare account.

## Durable Objects in detail

| | | |
| --- | --- | --- |
| `new_sqlite_classes` | ✓ | |
| `new_classes`, `renamed_classes`, `deleted_classes`, `transferred_classes` | ✗ | Refused |
| `locationHint` | ✓ | Accepted, the cloud decides by itself |
| `jurisdiction()` | ✗ | |
| Going back in time (`getBookmarkForTime`, …) | ✗ | Planned |
| Alarms in facets | ✗ | |

## In your code

| | | |
| --- | --- | --- |
| `fetch()` to the internet | ✓ | Not to private addresses or the machine itself |
| `connect()` for TCP, also with TLS | ✓ | The same rule |
| WebSockets, in and out | ✓ | |
| Streams, `CompressionStream`, `HTMLRewriter`, Web Crypto | ✓ | |
| WebAssembly from a `.wasm` file | ✓ | |
| `caches.default` | ✓ | Kept in memory on each machine. `fetch()` does not use it |
| `request.cf` | ✗ | Is there, but empty. `cf-connecting-ip` is missing too |
| `BroadcastChannel` | ✗ | |
| `eval`, `new Function` | ✗ | As on Cloudflare |

**Node.js with `nodejs_compat`:** `node:crypto`, `node:buffer`, `node:fs` (`/tmp`), `node:async_hooks` and `process.env` ✓. cello lists `assert`, `diagnostics_channel`, `events`, `os`, `path`, `stream`, `util` and parts of `zlib` ○. `setTimeout` from `node:timers` and `parse` from `node:url` do not work, use the global `setTimeout` and `URL` ✗. All others, among them `node:http` and `node:net`, can be imported but fail when you call them ✗.

## Other settings in the wrangler file

| Setting | What happens |
| --- | --- |
| `name`, `main`, `compatibility_date`, `compatibility_flags`, `migrations`, `triggers`, `no_bundle`, `env`, `$schema` | Used |
| `build`, `define`, `rules` | Used by wrangler when the project has a `package.json`, refused without |
| `account_id`, `dev`, `keep_vars`, `logpush`, `minify`, `observability`, `placement`, `preview_urls`, `route`, `routes`, `secrets`, `upload_source_maps`, `workers_dev` | Refused. Take them out |
| A flag or date cello does not know | Accepted without a word |
