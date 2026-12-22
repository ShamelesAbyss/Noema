# NOEMA Android Test

This is a separately installable ARM64 Android build of the shared native
NOEMA code, not the Chromium extension in a wrapper. It uses Miniquad's Android
GLES backend to render the same Rust simulation and UI. Its app-private normal
profile is `files/noema-desktop`; Frontier expedition data lives separately under
`files/expeditions`. No normal desktop profile or personal Moonlit Garden data is
bundled. Android backup is disabled. There is no storage permission.

Build on Linux using Java 17, Gradle 8.9, Android SDK/platform 35 and build tools
35.0.0, NDK 28.2.13676358, Rust's `aarch64-linux-android` target, and cargo-ndk 4.1.2.
Set `ANDROID_HOME` and `ANDROID_NDK_HOME`, then run `bash android/build-test.sh`.
The script verifies 16 KiB alignment, ARM64 ELF, native JNI exports, APK signature
and SHA-256. Java bridge source is fetched from an exact Miniquad 0.4.11 commit,
verified before substitution, and accompanied by upstream MIT and Apache notices.
Package verification is not Android launch or feature-parity proof.

This build uses a test-only debug certificate. A fresh CI runner can use a new
certificate, so do not remove a working installation just to upgrade: a signed
successor with the same test identity is required to preserve its local data.
The Windows and Linux builds and release pipeline are not replaced.

## Run and qualification

The touch hub opens the normal Aetherium renderer or one of the existing seeded
Frontier modes. In Frontier, tap the terrain to guide the scout; use two fingers
to pan and zoom, Follow to re-center, and Create/Open Wayledger to use the same
local seed journal format. A separate palette maps Aetherium touch actions into
the normal command handlers. Returning to the hub performs an explicit save;
backgrounding silences the mix but is not a promise of stream suspension or
power-loss durability.

[Android parity checklist](../docs/android-qualification.md). No release or
platform-parity claim is made from a signed build alone. In particular,
GrapheneOS lifecycle and IME behavior, fold and rotation, physical audio focus,
and Android-native document import/export still need device verification.

**DNA documents:** Open the Controls palette, choose **Export DNA**, then choose a location in the Android picker. A private copy is saved first. **Import DNA** reads only the chosen JSON file and uses the normal conflict rules; incompatible copies never replace existing specimens. Snapshot directories and full desktop profile migration are separate and are not imported here.
