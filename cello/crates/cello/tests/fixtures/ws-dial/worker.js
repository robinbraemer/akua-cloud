// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Modified by Ryuz Corp (Cello): a dialed WebSocket returned as the response. Apache-2.0.
import { DurableObject } from "cloudflare:workers";

// The upstream's 101 goes back to the caller untouched, as a proxy does it.
const dial = (request) => {
  const target = new URL(request.url).searchParams.get("target");
  return fetch(new Request(target, request));
};

export class Relay extends DurableObject {
  fetch(request) {
    return dial(request);
  }
}

export default {
  fetch(request, env) {
    if (new URL(request.url).pathname === "/object")
      return env.RELAY.get(env.RELAY.idFromName("relay")).fetch(request);
    return new Response("ok");
  },
};
