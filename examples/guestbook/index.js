import { DurableObject } from "cloudflare:workers";

// One object, one SQLite database. It moves to another server if this one dies.
export class Book extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS entry (id INTEGER PRIMARY KEY, name TEXT)");
  }
  sign(name) {
    this.ctx.storage.sql.exec("INSERT INTO entry (name) VALUES (?)", name);
  }
  names() {
    return this.ctx.storage.sql.exec("SELECT name FROM entry ORDER BY id").toArray().map((row) => row.name);
  }
}

export default {
  async fetch(request, env) {
    const book = env.BOOK.get(env.BOOK.idFromName("main"));
    if (request.method === "POST") await book.sign(await request.text());
    return Response.json(await book.names());
  },
};
