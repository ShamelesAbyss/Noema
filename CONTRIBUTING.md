# Contributing to NOEMA

NOEMA is an experimental artwork and desktop application. Keep its biological, linguistic, and sonic identity intact while improving reliability and clarity.

## Before changing code

- Read [AGENTS.md](AGENTS.md) for the permanent milestone/release contract and memorial-preservation requirement.
- Review [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) to understand the Rust modules and current data flow.
- Confirm that user-visible claims match functionality that is present and tested.

## Local checks

Use a current stable Rust toolchain. Linux developers need `pkg-config` and ALSA development headers (`libasound2-dev`). Run:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --locked --release
```

The GitHub Actions checks additionally compile on Windows x64 and Linux x64. For rendering or input changes, run the application interactively where a desktop environment is available and record any platform-specific gaps; headless compilation is not a GUI smoke test.

## Wikipedia content and provenance

- Treat MediaWiki response text and links as source data. Do not invent citations, taxonomy, authorities, counts, or article facts and render them as if Wikipedia supplied them.
- Clearly distinguish NOEMA's generated text, specimens, and diagrams from fetched material.
- Keep requests asynchronous, time-bounded, safely encoded, and recoverable. Do not block the render loop on network calls.
- Article links should route to the exact link title returned by the API. Preserve a clear way to open the source article.

## Pull requests and releases

Use focused commits and add regression tests for behavior changes. Update the changelog and documentation only to reflect completed behavior. Each meaningful completed milestone is released from `main` with a version-matched `vMAJOR.MINOR.PATCH` tag; the tag workflow must pass and publish downloadable binaries plus checksums. Do not create a release manually that bypasses the build gates.
