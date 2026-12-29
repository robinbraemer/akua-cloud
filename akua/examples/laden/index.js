import { DurableObject } from "cloudflare:workers";

export class Laden extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS bestellung (nr TEXT PRIMARY KEY)");
  }
  // Die feste Nummer verhindert, dass ein zweiter Versuch doppelt zählt.
  bestelle(nr) {
    this.ctx.storage.sql.exec("INSERT OR IGNORE INTO bestellung VALUES (?)", nr);
  }
  anzahl() {
    return this.ctx.storage.sql.exec("SELECT count(*) AS n FROM bestellung").one().n;
  }
}

export default {
  async fetch(request, env) {
    const laden = env.LADEN.get(env.LADEN.idFromName("eins"));
    if (request.method === "POST") {
      await laden.bestelle((await request.formData()).get("nr"));
      return Response.redirect(request.url, 303);
    }
    const n = await laden.anzahl();
    return new Response(
      `<!doctype html><html lang="de"><meta name="viewport" content="width=device-width"><title>Laden</title>
<style>body{font:17px/1.5 system-ui;max-width:26rem;margin:18vh auto;padding:0 1rem;color:#1b1b1f;background:#fff}h1{font-size:1.5rem;margin:0}
p{color:#5b5b66}button{font:inherit;padding:.6rem 1.1rem;border:0;border-radius:.5rem;background:#1b1b1f;color:#fff;cursor:pointer}</style>
<h1>Mein Laden</h1><p>${n} ${n === 1 ? "Bestellung" : "Bestellungen"}</p>
<form method="post"><input type="hidden" name="nr" value="${crypto.randomUUID()}"><button>Bestellen</button></form>`,
      { headers: { "content-type": "text/html; charset=utf-8" } },
    );
  },
};
