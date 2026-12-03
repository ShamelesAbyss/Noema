# Changelog

All notable NOEMA changes are recorded here. Versions follow Semantic Versioning.

## [0.2.0] — Awakening — 2026-12-03

### Added
- Versioned GitHub Actions gates for formatting, Clippy, automated tests, and Linux/Windows x64 compilation.
- Tag-triggered packaging and GitHub Releases with real desktop binaries and SHA-256 checksums.
- Regression tests for Wikipedia URL encoding and response parsing, lexicon bounds, procedural specimen determinism, and FM output/muting.
- Project architecture, release-process, roadmap, and contributor documentation.

### Changed
- Wikipedia article and search URLs now encode reserved and Unicode characters safely.
- The MediaWiki bridge now reports transport, parsing, and missing-article errors, coalesces queued navigation, and discards stale responses.
- Only article links returned by the Wikipedia API are navigable from article text.
- Replaced invented taxonomic ranks, authorities, diversity counts, pseudo-citations, generated list entries, and corrupt sample article prose with a clearly labeled synthetic startup seed and source-backed article-link views.
- Muted audio now advances voice envelopes silently instead of freezing notes; FM ratios use standard mathematical constants.
- Fixed startup cursor-velocity impulses, stale tether indices after article changes, stale link/hitbox metadata after text mutation, and fixed-range scrolling on longer articles.

### Known limitations
- No persistent Wikipedia article cache or offline reading yet.
- No saved settings, discovery journal, or session restoration yet.
- Interactive smoke testing on physical Windows and Linux desktop hardware remains important; the release build and test workflows do not certify every device or GPU.
- The taxonomy-style visualization from earlier versions is now an explicitly source-linked article explorer, not a taxonomy or phylogenetic diagram.
