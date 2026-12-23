# NOEMA Android qualification

Packaging, native runtime parity, and physical Fold behavior are three separate gates. This checklist applies to the Android port, not to the Chromium extension. Use synthetic data only; don't open or modify an existing personal profile while qualifying the port.

## Static package gate

Build ARM64 from the same pinned NOEMA and EIDOLITH revisions as the parity run. Sign the dedicated QA package after ZIP alignment with its own intended upgrade identity. Do not store the signing key or passwords in the repository, beside the APK, or in logs. Capturing a first signer does not authorize an upgrade: establish the fingerprint via a trusted build, then require that pin in all subsequent qualification runs. The checker accepts the intended application ID as an argument so a desktop version number or guessed package name cannot stand in for verification.

```sh
python3 -B scripts/test_verify_android_apk.py
python3 -B scripts/verify_android_apk.py NOEMA-android-arm64.apk \
  --package "$EXPECTED_APPLICATION_ID" \
  --apksigner "$ANDROID_BUILD_TOOLS/apksigner" \
  --zipalign "$ANDROID_BUILD_TOOLS/zipalign" \
  --aapt2 "$ANDROID_BUILD_TOOLS/aapt2" \
  --expected-cert-sha256 "$EXPECTED_QA_CERT_SHA256" > noema-android-artifact.json
```

Use Python 3.11+, current Android Build Tools with `zipalign -P`, and the corresponding SDK tool paths (on Windows use the installed executable or batch paths). `--capture-cert` replaces `--expected-cert-sha256` only for first-candidate enrollment. The verifier reads the provided APK, checks ARM64-only badging and launcher, checks a verified v2-or-newer signing scheme and a single signer, checks ZIP alignment and every native ELF's own load segment alignment, and emits JSON only on success. A successful receipt is **not** an Android launch or compatibility claim.

## Host/runtime gate (synthetic data only)

| Gate | Evidence |
| --- | --- |
| Install and signed upgrade | Install without an older app, launch; on an independent test device, upgrade from a prior dedicated QA package with the same ID and signer and a higher version code. Verify the synthetic saved state survives. |
| Shared runtime | Compare native Android and Windows using the same pinned revisions and synthetic seed. Check world identity, exact generated district memberships and deterministic specimen/genome outputs, not screenshot byte parity between drivers. |
| First launch | Offline boot into AETHERIUM; visit Thresholds, Moonlit Garden, Pelagic Waters and Knowledge Archive through touch. Confirm the core world, camera/follow, creature interactions, and settings are reachable without physical keyboard or mouse. Check opt-in search separately from cached/offline reading. |
| Artificial life and local data | Exercise create/follow, mutation and crossbreeding, specimen collection/save/reopen, circuit and observation tools, Android document import/export, and preserve app-local state across app/process restart. No test uses personal copies. |
| Frontier | Create seeded worlds by touch, guide the scout, visit all three worlds, invoke terrain sound and the ecology inspector; save a separate journal, close the process, reopen and confirm the settled world and exact surveyed district IDs. Wrong seed and duplicate create must leave the journal unchanged. F5-equivalent Save must not write regular profile data. |
| Audio and lifecycle | Verify audio/mute and volume, background/foreground, focus loss and recovery, activity recreation, offline state, touch/IME/back behavior, and consistent state after a document picker. Recording a callback is not proof of audible output. |
| Existing products | Run standard Windows/Linux and Chromium workflows; AETERNA content, legacy save formats and existing user data remain untouched. |

## Final physical check (Pixel 10 Pro Fold, GrapheneOS, no ADB)

Download the verified APK and follow GrapheneOS's per-source installation prompt for the downloader or Files app. Launch normally. Test both displays and both orientations: fold and unfold while exploring, inspecting a creature and using a keyboard/document picker; background and reopen; verify clear audio, touch hit targets, no stuck camera/rendering, and that a fresh process can reopen a synthetic journal. Capture a report with build ID, Android version, route and visible results. Never infer physical frame pacing, battery or GPU performance from packaging or emulator success. If a labeled preview does not implement a core feature, keep that item open instead of declaring Windows parity.
