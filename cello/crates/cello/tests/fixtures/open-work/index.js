// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
import { DurableObject, RpcTarget } from 'cloudflare:workers';
import { connect } from 'cloudflare:sockets';

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

class Held extends RpcTarget {
  constructor(object) {
    super();
    this.object = object;
  }
  touch() {
    this.object.log('touched');
    return 'touched';
  }
}

export class Part extends DurableObject {
  // The root alone knows whether it left memory, so the part reports there.
  async work(ms) {
    setTimeout(() => this.ctx.storage.kv.put('done', true), ms);
  }
  done() {
    return this.ctx.storage.kv.get('done') === true;
  }
}

// Each kind answers at once and leaves its work behind. What it finishes goes
// to storage, so the test also sees it after the object left memory.
export class Works extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    ctx.storage.sql.exec('CREATE TABLE IF NOT EXISTS log(what TEXT)');
    this.log('constructor');
  }
  log(what) {
    this.ctx.storage.sql.exec('INSERT INTO log VALUES(?)', what);
  }
  read() {
    return [...this.ctx.storage.sql.exec('SELECT what FROM log')].map((row) => row.what);
  }
  part() {
    return this.ctx.facets.get('part', () => ({ class: this.ctx.exports.Part }));
  }
  async partDone() {
    return this.part().done();
  }
  held() {
    return new Held(this);
  }
  async heldLate(ms) {
    await sleep(ms);
    return new Held(this);
  }
  chunks() {
    return new ReadableStream({
      async pull(controller) {
        await sleep(100);
        controller.enqueue(new Uint8Array(1));
      },
    });
  }
  settle() {
    this.settled();
  }
  async slow(ms) {
    await sleep(ms);
    return 'slow';
  }
  fetch(request) {
    if (request.headers.get('Upgrade') === 'websocket') {
      const [client, server] = Object.values(new WebSocketPair());
      server.accept();
      return new Response(null, { status: 101, webSocket: client });
    }
    this.ctx.waitUntil(new Promise(() => {}));
    return new Response('answered');
  }
  // It never accepted a socket that sleeps, so nobody can speak here.
  webSocketMessage(_, text) {
    this.log(`a stranger said ${text}`);
  }
  webSocketClose() {
    this.log('a stranger left');
  }
  async start(kind, ms, port) {
    const done = () => this.log('done');
    switch (kind) {
      case 'nothing':
        break;
      case 'waitUntil':
        this.ctx.waitUntil(new Promise(() => {}));
        break;
      case 'settledLater':
        this.ctx.waitUntil(new Promise((resolve) => { this.settled = resolve; }).then(() => sleep(100)).then(done));
        break;
      case 'signal':
        this.ctx.waitUntil(new Promise((resolve) => {
          this.signal = AbortSignal.timeout(ms);
          this.signal.addEventListener('abort', resolve);
        }).then(done));
        break;
      case 'tcpWaits':
        this.ctx.waitUntil((async () => {
          const writer = connect({ hostname: '127.0.0.1', port }).writable.getWriter();
          await writer.write(new Uint8Array(1));
          await new Promise((resolve) => { this.settled = resolve; });
          await writer.write(new Uint8Array(1));
        })().then(done, (error) => this.log(error.message)));
        break;
      case 'tcpClosed':
        this.ctx.waitUntil((async () => {
          const socket = connect({ hostname: '127.0.0.1', port });
          await socket.opened;
          await socket.close();
          await new Promise(() => {});
        })());
        break;
      case 'abort':
        this.log('kept');
        setInterval(() => {}, 100);
        setTimeout(() => this.ctx.abort('reset by the app'), ms);
        break;
      case 'setTimeout':
        setTimeout(done, ms);
        break;
      case 'setInterval':
        setInterval(() => this.log('tick'), ms);
        break;
      case 'fetch':
        fetch(`http://127.0.0.1:${port}/`).then((response) => response.text()).then(done);
        break;
      case 'tcp':
        connect({ hostname: '127.0.0.1', port }).readable.getReader().read().then(done);
        break;
      case 'rpc':
        this.env.OBJECTS.getByName('other').slow(ms).then(done);
        break;
      case 'block':
        // Later, because an answer waits for a block that already runs.
        setTimeout(() => this.ctx.blockConcurrencyWhile(() => sleep(ms - 500).then(done)), 500);
        break;
      case 'part':
        await this.part().work(ms);
        break;
      case 'steps':
        this.ctx.waitUntil((async () => {
          for (let step = 0; step < 6; step++) {
            await sleep(ms);
            this.log('step');
          }
        })());
        break;
    }
  }
  async hold(name, ms) {
    using held = await this.env.OBJECTS.getByName(name).held();
    await sleep(ms);
    return await held.touch();
  }
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const [, action, name] = url.pathname.split('/');
    const ms = Number(url.searchParams.get('ms'));
    const object = env.OBJECTS.getByName(name);
    switch (action) {
      case 'start':
        await object.start(name.split('-')[0], ms, Number(url.searchParams.get('port')));
        return new Response('started');
      case 'fetch':
        return object.fetch(request);
      case 'worker-holds': {
        using held = await object.held();
        await sleep(ms);
        return new Response(await held.touch());
      }
      case 'worker-touches': {
        using held = await object.held();
        for (let round = 0; round < 3; round++) {
          await sleep(ms);
          await held.touch();
        }
        return new Response('touched');
      }
      // The target arrives when nobody waits for it any more.
      case 'worker-gives-up':
        await Promise.race([object.heldLate(500), sleep(100)]);
        return new Response('gave up');
      case 'worker-reads-once':
        await (await object.chunks()).getReader().read();
        return new Response('read');
      case 'slow':
        return new Response(await object.slow(ms));
      case 'settle':
        await object.settle();
        return new Response('settled');
      case 'object-holds':
        return new Response(await env.OBJECTS.getByName('holder').hold(name, ms));
      case 'part':
        return new Response(String(await object.partDone()));
      case 'read':
        return Response.json(await object.read());
    }
    return new Response('unknown', { status: 404 });
  },
};
