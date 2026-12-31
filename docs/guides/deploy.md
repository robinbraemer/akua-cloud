# Deploy your project

akua reads the `wrangler.jsonc`, `wrangler.json` or `wrangler.toml` you already have. You need a [running cloud](../getting-started.md).

```sh
akua deploy            # the folder you are in
akua deploy my-app     # another one
```

## TypeScript, npm packages, or more than one file

The project needs a `package.json` and its own `wrangler`. akua uses it only to build. Your app and its data do not go to Cloudflare, but wrangler sends usage data there unless you switch that off:

```sh
bun add -d wrangler     # or npm install -D wrangler
WRANGLER_SEND_METRICS=false akua deploy
```

One plain JavaScript file needs neither.

## A project from a template

- **From [cloudflare/templates](https://github.com/cloudflare/templates):** take `observability` and `upload_source_maps` out of the wrangler file. All 41 templates have them (December 31, 2026), and akua refuses both.
- **From `cf init`:** it writes a `cloudflare.config.ts`, which akua cannot read yet. Write a `wrangler.jsonc` next to it, with `name`, `main`, `compatibility_date` and your bindings.

## A build command of your own

If your wrangler file has `"build": { "command": … }`, that command does not find the tools of the project yet, and you see for example `esbuild: command not found`. Until this is fixed, name their folder:

```sh
cd my-app
PATH="$PWD/node_modules/.bin:$PATH" akua deploy
```

## Settings to take out first

akua refuses what it does not know, so that nothing is missing without you noticing. These lines are common and stop a deploy:

| In your wrangler file | Do this |
| --- | --- |
| `observability`, `upload_source_maps`, `workers_dev`, `preview_urls`, `routes`, `account_id`, `placement`, `minify` | Remove it. It has no meaning here yet |
| `new_classes` in `migrations` | Write `new_sqlite_classes`. Every Durable Object here has SQLite |
| Numbers or objects in `vars` | Write them as text, and use `JSON.parse` in your code |

If you deploy the same project to Cloudflare too, keep a second folder or file for that. akua always takes the first it finds of `wrangler.jsonc`, `wrangler.json` and `wrangler.toml`.

[All settings and features](../reference/workers.md)

## Databases, KV and buckets

You do not have to create them first. They exist as soon as your app uses them, and the ids in your file can be any text.

There is no command for D1 migrations yet. Create your tables from the app: `CREATE TABLE IF NOT EXISTS …`.

## Static files

For now the files in `assets` are not served by themselves. Your Worker has to pass them on. For a site without any code, this is the whole Worker:

```js
export default { fetch: (request, env) => env.ASSETS.fetch(request) };
```

```jsonc
{
  "name": "site",
  "main": "index.js",
  "compatibility_date": "2026-01-01",
  "assets": { "directory": "public", "binding": "ASSETS" }
}
```

Everything in that folder becomes readable for whoever can open the app. A hidden file in it stops the deploy.

## Secrets

There is no command for secrets yet. A value in `vars` works, but it is plain text in your project and in the storage.

## What gets uploaded

The built program, WebAssembly files, the static files and your settings. Nothing else in the folder leaves your machine. A package may have 64 MB at most, compressed.
