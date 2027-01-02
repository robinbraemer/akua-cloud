# Share a database between apps

A service is an app that other apps use. [`examples/database`](https://github.com/robinbraemer/akua-cloud/blob/main/examples/database) is one: every name you give it is a SQLite database of its own. [`examples/orders`](https://github.com/robinbraemer/akua-cloud/blob/main/examples/orders) uses it.

Deploy the service first, then the app:

```sh
akua deploy examples/database
akua deploy examples/orders
akua open orders
```

In a second terminal:

```sh
curl http://orders.localhost:4400 -d "one cloud"     # [{"id":1,"item":"one cloud"}]
```

## Use it in your own app

Add one line to your wrangler file:

```jsonc
"services": [{ "binding": "DB", "service": "database", "entrypoint": "Databases" }]
```

and call it:

```js
const rows = await env.DB.query("shop", "SELECT * FROM orders WHERE item = ?", "one cloud");
```

Every app that names `"shop"` works on the same data. The app can call the one function that `Databases` offers, and nothing else of that service. You can replace either of them while the other runs.

## Good to know

- Any app in your cloud can bind to it and open any database by its name. All apps of a cloud [trust each other](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#known-gaps).
- A service can return data, but no streams, functions or `Response` objects yet. For those, call its `fetch()`.
- For one app alone, a Durable Object or a D1 binding is simpler.
