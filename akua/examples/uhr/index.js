import { DurableObject } from "cloudflare:workers";

// Zählt jede Minute eins weiter, auch wenn niemand hinsieht.
export class Uhr extends DurableObject {
  async tick() {
    await this.ctx.storage.put("minuten", (await this.minuten()) + 1);
  }
  async minuten() {
    return (await this.ctx.storage.get("minuten")) ?? 0;
  }
}

const uhr = (env) => env.UHR.get(env.UHR.idFromName("eins"));

export default {
  scheduled: (event, env) => uhr(env).tick(),
  async fetch(request, env) {
    const n = await uhr(env).minuten();
    return new Response(
      `<!doctype html><html lang="de"><meta name="viewport" content="width=device-width"><meta http-equiv="refresh" content="10"><title>Uhr</title>
<style>body{font:17px/1.5 system-ui;max-width:26rem;margin:18vh auto;padding:0 1rem;color:#1b1b1f;background:#fff}h1{font-size:1.5rem;margin:0}p{color:#5b5b66}</style>
<h1>Meine Uhr</h1><p>Läuft seit ${n} ${n === 1 ? "Minute" : "Minuten"}.</p>`,
      { headers: { "content-type": "text/html; charset=utf-8" } },
    );
  },
};
