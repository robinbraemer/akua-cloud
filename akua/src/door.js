// Which app answers? The first part of the name says it: http://laden.localhost:4400
const binding = (app) => "app_" + app.replaceAll("-", "_");
// Exactly these names. Any other could belong to a foreign page that points its name at this machine to read private apps.
const ours = /^(?:([a-z0-9-]+)\.)?localhost$/;

export default {
  fetch(request, env) {
    const url = new URL(request.url);
    // The rehearsal before a deploy, see `rehearse` in cello.rs. No visitor is told anything here.
    if (url.hostname === "akua-door") return new Response("ok");
    const name = url.hostname.match(ours);
    if (!name) return new Response("Diese Adresse gibt es hier nicht", { status: 404 });
    // A browser lets any page open a WebSocket to here, send a form or embed a picture, and tells about it. Only our own may.
    // From elsewhere a person can still follow a link.
    // To a browser two apps here are strangers as well, so for pictures and frames the page that shows them counts.
    const embedded = request.headers.get("sec-fetch-site") === "cross-site" && request.headers.get("sec-fetch-dest") !== "document";
    const from = request.headers.get("origin") ?? (embedded ? request.headers.get("referer") ?? "" : null);
    const known = from && URL.canParse(from) && new URL(from);
    const foreign = from !== null && (!known || known.protocol !== "http:" || !ours.test(known.hostname) || known.port !== url.port);
    if (foreign) return new Response("Von einer fremden Seite geht das nicht", { status: 403 });
    const app = name[1] && env[binding(name[1])];
    if (app) return app.fetch(request);
    // Only the owner gets this far, through `akua open`. So it may say what there is.
    const apps = Object.keys(env).filter((key) => key.startsWith("app_")).map((key) => key.slice(4).replaceAll("_", "-"));
    const port = url.port && `:${url.port}`;
    return new Response(
      `<!doctype html><html lang="de"><meta name="viewport" content="width=device-width"><title>Deine Apps</title>
<style>body{font:17px/1.5 system-ui;max-width:26rem;margin:18vh auto;padding:0 1rem;color:#1b1b1f;background:#fff}h1{font-size:1.5rem;margin:0 0 .5rem}
a{display:block;padding:.6rem 0;color:inherit;border-top:1px solid #e4e4ea}@media(prefers-color-scheme:dark){body{color:#eee;background:#111}a{border-color:#333}}</style>
<h1>${!name[1] ? "Deine Apps" : "Diese App gibt es nicht"}</h1>${apps.map((name) => `<a href="http://${name}.localhost${port}/">${name}</a>`).join("")}`,
      { status: !name[1] ? 200 : 404, headers: { "content-type": "text/html; charset=utf-8" } },
    );
  },
};
