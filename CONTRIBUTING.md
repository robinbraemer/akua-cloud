# Contributing

The project is not open for contributions yet: the license is not decided, and development happens in another repository from which this one is generated. This page is for finding your way in the code.

## Where things are

| | |
| --- | --- |
| [`akua/`](akua) | The program every machine runs, about 2,200 lines of Rust. [Map of the files](akua/README.md) |
| [`cello/`](cello) | The runtime, [with changes of ours](docs/cello-changes.md) |
| [`examples/`](examples), [`akua/examples/`](akua/examples) | Small apps, and a [service](examples/database) that other apps use. The tests use the second folder |
| [`docs/`](docs) | These pages, with their pictures in `docs/images` |
| [`scripts/build.sh`](scripts/build.sh) | Builds everything for this machine |
| [`scripts/images/`](scripts/images) | Draws all pictures, for light and dark pages, wide and narrow, and the ones for sharing: `bun install && bun draw.ts` there. The letters are outlines of [Inter](https://rsms.me/inter/) and [Geist Mono](https://vercel.com/font) (both OFL) |
| [`scripts/sync.sh`](scripts/sync.sh) | Refreshes `akua/` and `cello/` from one commit of the development repository, one way |

## Test

```sh
cd akua
cargo test                                                # quick, touches nothing
cargo test --test story_8 -- --ignored --nocapture        # a cloud on this Mac, in a folder of its own
```

The second one needs `sh scripts/build.sh` first. The tests `story_1` to `story_5` play on four machines, described in [`akua/tests/maschinen/mod.rs`](akua/tests/maschinen/mod.rs). They wipe those machines, and expect them to be set up by hand, for which there is no guide yet. Their names were changed for this repository.

## How we work

- Look at how Cloudflare does it first, and deviate only for a good reason.
- Every feature has one test that uses it like a person would.
- Every number comes with how it was measured and what it does not prove.
- Small and simple before complete.
