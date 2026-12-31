# Guestbook

A list of names in one Durable Object with SQLite. `POST` adds a name, `GET` returns all of them.

```sh
akua deploy examples/guestbook
akua open guestbook
```

In a second terminal:

```sh
curl http://guestbook.localhost:4400 -d Ada     # ["Ada"]
curl http://guestbook.localhost:4400            # ["Ada"]
```
