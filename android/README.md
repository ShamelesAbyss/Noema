# NOEMA Wilds · Android Test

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

The Wilds test uses its own app ID, `com.shamelesabyss.noema.android.wild.adaptive`,
so it installs alongside earlier Android tests without touching their
data. Open **NOEMA Wilds Adaptive** from the launcher.

The QA APK uses a test certificate. The release collection includes a non-debuggable Adaptive Android APK signed with a CI test certificate. A fresh CI runner can use a new
certificate, so do not remove a working installation just to upgrade: a signed
successor with the same test identity is required to preserve its local data.
The Windows and Linux builds and release pipeline are not replaced.

## Run and qualification

The touch hub adapts between one, two, and three columns so all destinations remain
available in both compact portrait and short landscape. **Hatch New Ecosystem** creates a fresh random seed, new terrain, and a new roster. **Resume Last Ecosystem** restores the previous seed and its locally saved residents. The
normal Aetherium, nursery and Frontier entries are still available.

- Drag with one finger to move the camera without commanding a creature.
- Pinch to zoom around your fingers; move both fingers together to pan.
- Tap a creature to open its full-screen live inspector. Pinch inside it for up to 10× magnification, and drag to look around.
- In Frontier, tap terrain to guide the scout, or tap a resident to inspect it
  with **Life** enabled. **Follow** re-centers the scout.
- Frontier **Create/Open Wayledger** uses the existing local seed journal format.

The paged **Controls** palette exposes native actions without a keyboard. **Sound & Display** shows playback status and master volume. Android’s physical volume buttons target the media stream. The desktop memorial is not an entry point in Android.
Returning to the hub saves explicitly. Backgrounding silences the mix but does
not imply stream suspension or power-loss durability.

## Watch the grove

Seeded NOEMA founders draw different morphologies, sonic traits, and behavioral weights from native genomes. A shared seeded geography controls waterways, landmarks, current, and the EIDOLITH-backed terrain presentation. The existing neural controller, hunger, crowding and encounter memories influence movement, choosing food and returning to familiar residents.
Eating dims a bed, which grows back. Nearby companions exchange an audible
call and a visual trace; a field note names the individuals when it happens. Feeding notes use EIDOLITH RESONANCE to sample the same water and shelter geography.
The environment still drives the original current, locomotion, nursery and sound
systems. You can watch, pan away, or inspect a creature. The Biosphere checkpoint saves food stocks, season, learned watch memories, life state, genealogy, and resident profiles. The app does not simulate continuously in the background.

Wilds data lives under a separate app-private, seed-specific directory. The Biosphere checkpoint restores creature and resource state. This is an Android test, not a migration or a
claim of full Windows parity. On desktop development builds the same route is
available as `noema --living-jar SEED NEW_DIRECTORY`.

[Android parity checklist](../docs/android-qualification.md). No release or
platform-parity claim is made from a signed build alone. In particular,
GrapheneOS lifecycle and IME behavior, fold and rotation, physical audio focus,
and Android-native document import/export still need device verification.

**DNA documents:** Open the Controls palette, choose **Export DNA**, then choose a location in the Android picker. A private copy is saved first. **Import DNA** reads only the chosen JSON file and uses the normal conflict rules; incompatible copies never replace existing specimens. Snapshot directories and full desktop profile migration are separate and are not imported here.


## Wilds experimental build

Thirty-two founders share each new world, with room for up to 64 live residents as families grow. Up to eight near the camera use full native rigs and neural watch behavior. Distant residents are individually tracked and use a coarser environment/energy model, not background rigs or audio. The headless model can simulate up to 512; this build does not claim 512 visible or GPU-rendered organisms.

Lakes, islands, and waterways affect the terrain shader and native physical flow. World moisture and plant growth determine the available forage. Grazers consume plants; nearby predators can catch exposed prey; scavengers and decay share the same remaining stock. Death returns nutrients through decay. Viable nearby adults that remain in shelter can produce actual NOEMA descendants, with inherited anatomy and neural traits.

Use Controls → Biosphere for ecology pause/speed and the World Journal. The microscope shows full body, neural activity and organ excitation layers. In wide view the microscope sits beside the world. The World Library reopens local worlds by their own seeds. A recovered checkpoint is intentionally read-only. The separate Android package does not migrate previous tester stores or access the desktop memorial.

Known scope: the optional capped offline preview estimates climate and soil changes only, never moves or ages creatures, no sweeping claim of Android performance, and no Vulkan renderer switch. Deep distant behavior is coarser than the near simulation and the journal does not yet graph all history.

### NOEMA Wilds tester

A fresh hatch places 32 unique founders in resource-aware colonies: 19 grazers,
8 scavengers, and 5 hunters before any user-supplied specimens. Terrain and
water influence placement, safe cover, and the paths creatures take. Hunters
stalk and pursue; threatened grazers can flee or hide after sensing danger.
These choices use inherited TinyBrain weights and short-lived alarm memory,
not an external model. Calm, sufficiently fed adults can produce offspring;
death returns organic matter to the habitat. Creatures outside the view still
take part in the ecosystem with cheaper movement, but do not use full rigs or
emit offscreen audio.

Open **Controls → Biosphere → World Journal** to see living founders,
descendants, and the highest surviving generation. Tap a habitat or a point
on the atlas to visit, even if nobody lives there. **Latest activity** goes
to a recorded event if available. Tap a creature to see its life stage,
energy, family, and current instinct in the microscope. **Seeking a nest**
means it is traveling toward a shared site, not that mating has occurred.
Not every hunt ends in a catch and not every world remains populated
indefinitely. If a population dies out, its archived world displays the
founder count, births, duration and deepest generation born in that world.
Imported founders' earlier generations do not inflate that depth.

Wilds Adaptive installs alongside both the earlier Wilds build and Biosphere under its own Android application ID.
Neither existing tester saves nor desktop installations are migrated or
overwritten. The app works locally; it does not simulate indefinitely in the
background. Hosted packaging and emulator results do not establish Fold
thermals, hardware volume, GPU timing, or panel frame rate.

**Wilds field update.** Each new world uses two pinned EIDOLITH Cosmogenesis
plans to lay out ten land biomes plus open water. The same field colors the
Android terrain, shapes the plants you see, and sets how much forage each
soil cell can regrow. The Journal can jump to an inhabited biome. Inspect a
resident to see its generation and current local fit; fit affects energy
use, patch choice, and yield from food actually eaten, not its DNA.
Young grazers extract more energy from the same finite bite. Mature local
descendants can seek dry sheltered rendezvous farther away when no nearby
pair takes priority, but they still need ordinary close contact, time,
enough reserve, and unrelated parents to produce offspring. Moving across
a biome boundary cannot change a creature's inherited traits.

Graze, strike, hatch, and scavenging cues follow committed simulation
events. Creature duets use their original DNA-derived voices; EIDOLITH
RESONANCE shapes each voice's acoustic path. Ambient sound follows the
viewed biome and does not switch at every small boundary crossing. This
build still uses NOEMA's existing Android graphics backend; feeding
EIDOLITH biome fields to the terrain shader is not a Vulkan cutover.

**Observe a world without sharing a save.** Open **Controls → Biosphere →
Export ecology report**, then choose a destination in Android Files. The
report contains the playable world's seed, elapsed simulation time, live
counts and lineage depth per biome, producer stock and aggregate events.
It does not include a save, creature names, IDs, DNA, raw journal text, or
device information. A world can send nothing unless you choose to share the
export. The new forage budget also preserves wetter pockets through a drought
without giving exposed regions free plant stock.
