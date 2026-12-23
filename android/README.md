# NOEMA Living Jar · Android Test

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

The Living Jar test uses its own app ID, `com.shamelesabyss.noema.android.jar`,
so it installs alongside both earlier Android tests without touching their
data. Open **NOEMA Living Jar** from the launcher.

This build uses a test-only debug certificate. A fresh CI runner can use a new
certificate, so do not remove a working installation just to upgrade: a signed
successor with the same test identity is required to preserve its local data.
The Windows and Linux builds and release pipeline are not replaced.

## Run and qualification

The touch hub adapts between one and two columns so all destinations remain
available in both compact portrait and short landscape. **Watch Living Jar**
opens an isolated seeded Aetherium grove from the same native runtime. The
normal Aetherium, nursery and Frontier entries are still available.

- Drag with one finger to move the camera without commanding a creature.
- Pinch to zoom around your fingers; move both fingers together to pan.
- Tap a creature in Aetherium to open its inspector. Tap open ground to guide it.
- In Frontier, tap terrain to guide the scout, or tap a resident to inspect it
  with **Life** enabled. **Follow** re-centers the scout.
- Frontier **Create/Open Wayledger** uses the existing local seed journal format.

The Aetherium controls palette still dispatches the original native actions.
Returning to the hub saves explicitly. Backgrounding silences the mix but does
not imply stream suspension or power-loss durability.

## Watch the grove

Six native NOEMA creature body plans share the same seeded Aetherium terrain.
They choose among glowbeds based on hunger, abundance, distance and crowding.
Eating dims a bed, which grows back. Nearby companions exchange an audible
call and a visual trace; a caption reports the event when it actually happens.
The environment still drives the original current, locomotion, nursery and sound
systems. You can sit and watch, pan away or inspect a creature.

Jar data lives under a separate app-private, seed-specific directory. Its saved
creatures and existing world records can reopen; food levels and recent
encounters are session-only. This is an Android test, not a migration or a
claim of full Windows parity. On desktop development builds the same route is
available as `noema --living-jar SEED NEW_DIRECTORY`.

[Android parity checklist](../docs/android-qualification.md). No release or
platform-parity claim is made from a signed build alone. In particular,
GrapheneOS lifecycle and IME behavior, fold and rotation, physical audio focus,
and Android-native document import/export still need device verification.

**DNA documents:** Open the Controls palette, choose **Export DNA**, then choose a location in the Android picker. A private copy is saved first. **Import DNA** reads only the chosen JSON file and uses the normal conflict rules; incompatible copies never replace existing specimens. Snapshot directories and full desktop profile migration are separate and are not imported here.
