// Die Haustür ohne cello: bun tests/tuer.ts
const tuer = (await import("../src/door.js")).default
const env = { app_laden: { fetch: () => new Response("LADEN") } }, L = "http://laden.localhost:4400/"
let falsch = 0
const p = async (soll: number, url: string, headers: Record<string, string> = {}) => { const r = await tuer.fetch(new Request(url, { headers }), env); if (r.status !== soll) { falsch++; console.log("FALSCH", url, headers, r.status, "statt", soll) } }
await p(200, L); await p(200, L, { origin: "http://laden.localhost:4400" }); await p(200, L, { origin: "http://localhost:4400" })
for (const o of ["https://boese.example", "http://localhost.boese.example", "null", "http://localhost:5173", "http://localhost", "https://laden.localhost:4400", "quatsch"]) await p(403, L, { origin: o })
await p(403, L, { "sec-fetch-site": "cross-site", "sec-fetch-dest": "image" }); await p(403, L, { "sec-fetch-site": "cross-site", "sec-fetch-dest": "iframe" }); await p(403, L, { "sec-fetch-site": "cross-site" })
await p(200, L, { "sec-fetch-site": "cross-site", "sec-fetch-dest": "document" }); await p(200, L, { "sec-fetch-site": "none", "sec-fetch-dest": "document" }); await p(200, L, { "sec-fetch-site": "same-origin", "sec-fetch-dest": "image" })
await p(200, "http://akua-door/"); await p(404, "http://boese.example/"); await p(200, "http://localhost:4400/"); await p(404, "http://fremd.localhost:4400/"); await p(200, "http://localhost/", { origin: "http://localhost" })
const bild = { "sec-fetch-site": "cross-site", "sec-fetch-dest": "image" }
await p(200, L, { ...bild, referer: "http://uhr.localhost:4400/seite" }); await p(403, L, { ...bild, referer: "http://localhost:5173/" }); await p(403, L, { ...bild, referer: "https://boese.example/" })
console.log(`Haustür: 24 Fälle, ${falsch} falsch`)
