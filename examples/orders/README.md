# Orders

A list of orders in a database of the [`database`](../database) service, which has to be deployed first.

```sh
akua deploy examples/database
akua deploy examples/orders
akua open orders
```

In a second terminal:

```sh
curl http://orders.localhost:4400 -d "one cloud"     # [{"id":1,"item":"one cloud"}]
```

The link between the two is the line `services` in [`wrangler.jsonc`](wrangler.jsonc).
