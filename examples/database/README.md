# Database

A service that gives other apps as many SQLite databases as they like, each in a Durable Object of its own. It has no page, so opening it in the browser says so.

```sh
akua deploy examples/database
```

[`orders`](../orders) uses it. [How to use it in your own app](../../docs/guides/shared-database.md#use-it-in-your-own-app).

Any app in your cloud that binds to it can run any SQL in any of its databases. If you want less than that, offer functions such as `addOrder()` instead of `query()`.
