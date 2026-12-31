# Contributing

**We cannot take changes yet.** We have not settled the terms for them, and `akua/` and `cello/` here are generated from another repository, so changes made to them here get lost. This page helps you to build it, test it and find your way in the code. Reports of what is broken and ideas are welcome. [How we treat each other](.github/CODE_OF_CONDUCT.md) and [how to report a security hole](.github/SECURITY.md).

## Build

```sh
sh scripts/build.sh
```

You need [Rust](https://rustup.rs) and a C compiler (on a Mac: `xcode-select --install`). It builds cello first and then akua, which carries cello inside. The result is `akua/target/release/akua`, for the kind of machine you build on.

## Test

```sh
sh scripts/check.sh                                  # links and language in seconds, the examples too once akua is built
cd akua
cargo test                                           # quick, touches nothing
cargo test --test story_8 -- --ignored --nocapture   # a cloud on this Mac, in a folder of its own
```

The last one needs a build first. `scripts/check.sh` deploys the examples only if there is a build. On GitHub the same runs as [`check`](.github/workflows/check.yml), for now only by hand.

The tests `story_1` to `story_5` play on four machines, described in [`akua/tests/maschinen/mod.rs`](akua/tests/maschinen/mod.rs). **They wipe those machines.** They expect them to be set up by hand, for which there is no guide yet.

cello has tests of its own, see [its guide](cello/CONTRIBUTING.md).

## Where things are

| Where | What |
| --- | --- |
| [`akua/`](akua) | The program every machine runs, about 2,300 lines of Rust. [Map of the files](akua/README.md) |
| [`cello/`](cello) | The runtime, [with changes of ours](docs/cello-changes.md) |
| [`docs/`](docs/README.md) | The documentation, with its pictures in `docs/images` |
| [`examples/`](examples) | Small apps to deploy and copy from |
| [`scripts/build.sh`](scripts/build.sh) | Builds everything |
| [`scripts/check.sh`](scripts/check.sh) | Checks the documentation and the examples |
| [`scripts/images/`](scripts/images) | Draws all pictures: `bun install && bun draw.ts` there. The letters are outlines of [Inter](https://rsms.me/inter/) and [Geist Mono](https://vercel.com/font) (both OFL) |

## What we look for

- **Like Cloudflare.** We look at how Cloudflare does it first, and differ only for a good reason.
- **A script instead of a feature.** If an app can do it, it does not belong in the base. [The three questions](docs/architecture.md#what-belongs-in-the-base)
- **One test that uses it like a person would,** for every feature.
- **Numbers with a story.** How it was measured, how often, and what it does not prove.
- **Small and simple before complete.**

Documentation is plain English in short sentences. It describes what works today. What is missing goes into the [status](docs/status.md).
