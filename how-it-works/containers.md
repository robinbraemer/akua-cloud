# Containers

**coming**: Decided, and not built yet. This page shows how it will be.

The app says what it needs. The cloud says how it runs.

Most apps are a few files of JavaScript. Some things cannot be: a video converter, `cargo test`, a Postgres. For those an app asks for a container, a small Linux with everything in it that the program needs.

The app asks for it in the same words everywhere. What happens then is up to the cloud it runs in.

> Picture: The same app, unchanged, in two clouds. In yours its container starts next to it on the same machine. In the cloud of your customer the same container starts on another machine, inside a small virtual machine. The app does not know the difference.

## What the app says

"I need this image, this big." The calls are the ones of [Cloudflare Containers](https://developers.cloudflare.com/containers/), with Cloudflare's own package. An app that runs there will run here.

```js title="index.js"
import { Container, getContainer } from "@cloudflare/containers";

export class Converter extends Container {
  defaultPort = 8080;
  sleepAfter = "10m";
}

export default {
  // One container per video. The first request starts it.
  fetch(request, env) {
    const video = new URL(request.url).pathname;
    return getContainer(env.CONVERTER, video).fetch(request);
  },
};
```

Image and size stand in the settings of the app. Nothing here names a machine, and nothing says what kind of wall the container gets.

## What the cloud decides

Behind these calls stands a script, and it belongs to the owner of the cloud. It decides which machine takes the container, which wall goes around it, when it sleeps, and what is saved before it does.

> Picture: An app asks for a container with Cloudflare's calls. A script behind them looks at the machines and picks the one that has room. The container starts there, and the data goes straight between the app and the container, not through the script.

You do not have to write one. Without a script of your own, the one that comes with akua starts the container right next to the app that asked, and that is all it does.

Step by step:

1. Your app calls its container for the first time.
2. The runtime sees that none is running and asks the script to start one. It says for which app and which object. The app cannot claim to be another one.
3. The script picks a machine and starts the container there.
4. From now on your app and its container talk directly. The script is only asked again to look, to stop, or to start anew.

So a slow script costs you a slow start, and never a slow answer.

## Who decides what

| You | You say | You never have to know |
| --- | --- | --- |
| **I build apps** | "I need this image, this big." | On which machine it runs, and behind which wall |
| **I sell software** | The same, once, inside my package | What the cloud of my customer looks like |
| **I run the cloud for others** | Which machines, which wall, when to sleep | What is inside the containers |
| **I want my own cloud** | "This app, yes. How its containers run, I decide." | How the app was built |

You can be all four on the same day. akua does not know these roles. It only knows keys, and what each key may do.

## Decide it yourself

Your script answers the same few calls that the runtime makes: start, look, wait for the end, stop, send a signal, run a command. Cloudflare's open runtime [draws the line at the same place](https://github.com/cloudflare/workerd/blob/main/src/workerd/io/container.capnp).

This one tries the machines one after the other. The first that manages it gets the container:

```js title="containers.js"
import { WorkerEntrypoint } from "cloudflare:workers";

export class Containers extends WorkerEntrypoint {
  async start(who, options) {
    for (const { name } of await this.env.HOSTS.list()) {
      // start-vm is a small program of yours on the machines.
      const host = this.env.HOSTS.get(name);
      const run = await host.exec(["start-vm", who, options.image]);
      const { stdout, exitCode } = await run.output();
      if (exitCode !== 0) continue;

      const place = { name, address: new TextDecoder().decode(stdout).trim() };
      await this.env.PLACES.put(who, JSON.stringify(place));
      return place;
    }
    throw new Error("No machine can take this container");
  }
  // status, monitor, destroy, signal and exec work the same way.
}
```

There is no list of features here that we would have to extend for you. Containers only on the machine with the graphics card, one customer never next to another, everything asleep at night: each is a few lines in your script. It works on the machines through [`HOSTS`](https://robinbraemer.github.io/akua-cloud/shape/servers-from-code.md).

## The wall around it

A container alone shares the kernel with its machine. That is fine for your own program, and too little for the code of strangers. So there are stronger walls:

| Wall | What it does | What it needs |
| --- | --- | --- |
| **Plain container** | Keeps programs out of each other's way | Nothing |
| **[gVisor](https://gvisor.dev)** | Puts a second, small kernel in between | Nothing special, so it also works on rented machines |
| **[Kata](https://katacontainers.io)** | Starts a small virtual machine with a kernel of its own | A machine that may start virtual machines. Many rented ones may not |

You will not need Docker on your machines. The part that starts containers is [containerd](https://github.com/containerd/containerd/blob/main/docs/runtime-v2.md), which also works inside Docker and Kubernetes, and it finds each kind of wall by its name.

## When something breaks

- **Your script has a mistake.** What runs goes on running. New containers do not start until it is fixed. Apps whose containers do not go through your script notice nothing.
- **The machine of a container dies.** The object starts a new one somewhere else.
- **A container stops, for whatever reason.** Its disk is gone with it. So whatever counts belongs into the object, which is copied to a second machine. The container is the hand, not the memory.

## More than Cloudflare has

Cloudflare's calls are the standard here, because many people know them. They are not the limit. If your cloud can do more, a virtual machine with a graphics card for example, offer it as a service of its own next to them. The usual calls stay the same, and apps that only know those go on working.

## Where it stands

akua does not run containers today. The direction is decided. The names, the calls to the script and the example are a draft.

[tried] We took Cloudflare's package as it is and put a script behind it that chooses between three machines. One could not start the container, so the next one got it. On the second call the app found the same container again, also after we had killed the runtime in between. When its machine was gone, a new one started on the third.

The machines and their virtual machines were stand-ins on one computer. The script was hooked in inside the app, not yet in the runtime. So this shows that Cloudflare's package can work with such a script, and not that containers work yet.

## Still open

[open question] Three things nobody has decided yet:

- **Never two at once.** A machine that is only cut off keeps its container running while another machine starts a new one. The proposal: every start gets a number and a deadline. A container ends by itself when nobody extends its deadline, and an old number is refused. We build this only together with a check that goes through every possible order of events.
- **What exactly the script is told.** Surely who asks, the image and the size. Perhaps more.
- **New kinds of walls.** The proposal: you install one on your machines, like any other program, and use it by its name.

One rule is already clear: the script must not run in a container that it would have to start itself.
