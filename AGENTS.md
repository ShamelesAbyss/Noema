# Instructions for Future NOEMA Development Agents

## Project identity and preservation

- Preserve NOEMA's experimental intersection of procedural life, knowledge exploration, generative sound, and interactive typography. Favor meaningful improvements over cosmetic-only work.
- Preserve the MIT license, existing Git history, and all memorial dedications. Never remove, overwrite, or rewrite the README dedication to Ashlan Haley Rapponotti; retain the creator's wording and dates unless the creator explicitly requests a change.
- Do not remove working features simply to reduce maintenance effort. Prefer evidence-based refactors and regression tests.

## Permanent milestone release policy

Every completed meaningful development milestone must be published as its own normal stable GitHub release. Do not stockpile finished milestones on `main`, create endless alpha/beta builds, or claim a release has succeeded before it is publicly verified.

For each milestone:

1. Implement substantive behavior and tests; do not declare an audit or plan complete work.
2. Run formatting, Clippy, tests, and applicable builds. Perform an interactive/runtime smoke test when a suitable desktop environment is available; state clearly when it is not.
3. Validate Windows x64 release compilation before claiming a Windows release. Validate Linux builds separately before distributing them.
4. Update the Cargo package version, `CHANGELOG.md`, and a detailed version-specific release note under `.github/releases/vMAJOR.MINOR.PATCH.md`.
5. Commit the complete tested milestone and push it to `main`.
6. Create the matching annotated or lightweight Git tag `vMAJOR.MINOR.PATCH` on that pushed commit.
7. Let `.github/workflows/release.yml` build and package the binaries and publish the GitHub release. Do not bypass its success gates or create a duplicate release.
8. Verify that the tag, release, downloadable executable packages, and SHA-256 files are publicly available before reporting completion.

Every release must include a versioned title, summary, feature/visual/fix/performance sections, actual testing/build results, known limitations, downloadable compiled binaries, and SHA-256 checksums. Source archives are not substitutes for executable assets. Never invent a test, runtime test, build, asset, or publication result.

The tag workflow expects the Cargo package version to match the tag, a matching `.github/releases/<tag>.md` note file, and a commit that is reachable from `main`. It refuses an existing release. Linux packages require the runtime libraries documented in README; Windows packages must contain the x64 executable.

## Wikimedia provenance and accuracy

- Display only content actually returned by the API as Wikipedia source content. Do not synthesize citation numbers, taxonomy, species counts, article authorities, or facts.
- Mark generated text, diagrams, and mutations as NOEMA-generated. Restrict article navigation to API-returned link titles. Keep HTTP asynchronous, encoded, timed, and resilient to errors.
- Describe caching, offline use, settings, saved discoveries, performance, and platform testing as planned until they exist and have passed tests.

## Documentation and quality

Keep README and release notes synchronized with shipped functionality, and update architecture/roadmap docs as behavior changes. Use these checks before release:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --locked --release
```
