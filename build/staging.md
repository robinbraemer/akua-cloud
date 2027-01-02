# Staging

A second copy of an app, with a name and data of its own. Add an environment to your wrangler file:

```jsonc
{
  "name": "guestbook",
  "main": "index.js",
  "compatibility_date": "2026-01-01",
  "durable_objects": { "bindings": [{ "name": "BOOK", "class_name": "Book" }] },
  "migrations": [{ "tag": "v1", "new_sqlite_classes": ["Book"] }],
  "env": {
    "staging": {
      "durable_objects": { "bindings": [{ "name": "BOOK", "class_name": "Book" }] }
    }
  }
}
```

```sh
akua deploy --env staging      # becomes the app guestbook-staging
akua open guestbook-staging
```

As with wrangler, bindings and `vars` are not inherited: `staging` names its own. `main`, `migrations`, `triggers` and `assets` are.

**KV, D1, R2 and queues are shared by name.** If both environments name the same `id`, `database_name`, `bucket_name` or `queue`, they use the same data. Give staging different ones. Durable Objects are always separate.

When you are happy, deploy without `--env`.
