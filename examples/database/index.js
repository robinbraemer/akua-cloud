import { DurableObject, WorkerEntrypoint } from "cloudflare:workers";

// One object is one SQLite database. It wakes up for a query and moves if its machine is gone.
export class Database extends DurableObject {
  query(sql, ...values) {
    return this.ctx.storage.sql.exec(sql, ...values).toArray();
  }
}

// What other apps get to see: one function. Nothing else of this service is within their reach.
export class Databases extends WorkerEntrypoint {
  query(name, sql, ...values) {
    return this.env.DATABASE.get(this.env.DATABASE.idFromName(name)).query(sql, ...values);
  }
}

export default { fetch: () => new Response("This service has no page. Bind to it.\n", { status: 404 }) };
