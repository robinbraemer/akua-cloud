# No standard pipeline

Your cloud looks for no file and expects no steps after a push.

## The question

Your code will lie next to your app, and somebody pushes a change. Then something should happen: test it, build it, show it, bring it live. What exactly?

## What we chose

**We do not say.** An app of yours gets the message "somebody pushed", and what it does then is its code. akua looks for no file with a special name, and knows no steps.

There will be examples: one that makes a preview for each branch, one that runs steps from the repository. They are examples. Copy one, change it, or leave it.

For a short time we had it differently. A file called `ci.js` was going to be the standard. It ran, it was short, and it was still wrong: from then on every cloud would have had our opinion of how people work.

## Why

- **An app can already do it.** Remember steps, wait for a yes, go on after a crash: these are [Workflows](https://robinbraemer.github.io/akua-cloud/ideas.md#3-trigger-steps-a-yes), and they are there anyway.
- **You know the language.** A pipeline file is a second one, with its own way to say "if", and you can only try it by pushing.
- **Two teams, two ways.** One wants a preview for everything. The other has no tests and says yes by hand. Both are right.

## One thing to watch

Whoever may push a branch may also change the script in it. If that script could go live by itself, pushing would be the same as deploying. So split it: **the repository says what is tested, your app says what may come of it.** The script gets only what your app hands it.

## What others do

- **GitHub** [looks into the folder](https://docs.github.com/en/actions/concepts/workflows-and-actions/workflows) `.github/workflows` for files written in YAML.
- **Cloudflare** has both: a finished way for the usual case, and for everything else [an event that wakes a Workflow](https://developers.cloudflare.com/artifacts/guides/build-and-deploy-on-push/) of yours. We only take the second.

## What we give up

- **Nothing happens by itself on the first day.** With others you push, and it is live. Here somebody has to choose an example first.
- **Every cloud does it a little differently.** Whoever comes new has to read the app. It is short.

## Where it stands

Nothing reacts to a push in akua yet. You type `akua deploy`, by hand or from any pipeline that you already have.

[tried] An app tested pushed code, made a preview for each branch, and brought `main` live after a yes. [What ran, and what it does not show](https://robinbraemer.github.io/akua-cloud/status.md#tried-in-experiments)

## What would change our mind

If everybody took the same example and changed nothing in it. Then it could come along switched on, and still be an app that you can throw out.
