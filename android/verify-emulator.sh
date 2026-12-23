#!/usr/bin/env bash
# Synthetic x86_64 hosted smoke only. No ADB or USB debugging on user devices.
set -euo pipefail
cd "$(dirname "$0")/.."
pkg=com.shamelesabyss.noema.android.wild.adaptive
primary_out=android/app/build/emulator-evidence
out="$primary_out"
emulator_user="$PWD/android/app/build/noema-emulator-user"
emulator_port=5554
# Keep the exact qualified seed and artifacts as the unmodified default route.
smoke_seed=5952368954641599961
emulator_extra=()
case "${1-}" in
  '') contrast=0 ;;
  --contrast)
    contrast=1
    smoke_seed=1
    out=android/app/build/emulator-evidence-contrast
    emulator_user="$PWD/android/app/build/noema-emulator-user-contrast"
    emulator_port=5556
    emulator_extra=(-wipe-data)
    [[ -s "$primary_out/wilds-early.json" ]] || {
      echo 'A qualified primary checkpoint is required before contrast.' >&2
      exit 1
    }
    ;;
  *) printf 'Unexpected smoke mode: %s\n' "$1" >&2; exit 2 ;;
esac
mkdir -p "$out"
sdk="${ANDROID_HOME:?Set ANDROID_HOME to the tested SDK}"
export ANDROID_HOME="$sdk" ANDROID_SDK_ROOT="$sdk"
export PATH="$sdk/platform-tools:$sdk/emulator:$PATH"
# avdmanager and the emulator must use the same private, writable user and AVD dirs.
export ANDROID_USER_HOME="$emulator_user"
export ANDROID_AVD_HOME="$ANDROID_USER_HOME/avd"
export ANDROID_SERIAL="emulator-$emulator_port"
mkdir -p "$ANDROID_AVD_HOME"
logs="$out/emulator.log"
system_image='system-images;android-35;google_apis;x86_64'
printf 'no\n' | timeout 45 "$sdk/cmdline-tools/latest/bin/avdmanager" create avd \
  --force --name noema-ci --path "$ANDROID_AVD_HOME/noema-ci.avd" --package "$system_image" \
  2>&1 | tee "$out/avd-create.log"
timeout 15 emulator -list-avds | tee "$out/avd-list.txt"
if [[ ! -s "$ANDROID_AVD_HOME/noema-ci.ini" ||
      ! -s "$ANDROID_AVD_HOME/noema-ci.avd/config.ini" ]] ||
   ! grep -Fxq noema-ci "$out/avd-list.txt"; then
  printf 'noema-ci was not registered in ANDROID_AVD_HOME: %s\n' "$ANDROID_AVD_HOME" >&2
  exit 1
fi
emulator -accel-check
emulator -port "$emulator_port" -avd noema-ci -no-window -no-audio -no-boot-anim -no-snapshot \
  -gpu swiftshader_indirect "${emulator_extra[@]}" >"$logs" 2>&1 &
emulator_pid=$!
cleanup() {
  if [[ "$(timeout 5 adb get-state 2>/dev/null || true)" == device ]]; then
    timeout 12 adb exec-out screencap -p > "$out/last-screen.png" 2>/dev/null || true
    timeout 12 adb logcat -d -s AndroidRuntime SAPP libc DEBUG > "$out/native-log.txt" 2>&1 || true
    timeout 10 adb emu kill >/dev/null 2>&1 || true
  fi
  kill "$emulator_pid" 2>/dev/null || true
}
trap cleanup EXIT
boot_deadline=$((SECONDS + 160))
powered=
while ((SECONDS < boot_deadline)); do
  if ! kill -0 "$emulator_pid" 2>/dev/null; then
    printf 'Emulator exited before Android completed boot.\n' >&2
    cat "$logs" >&2
    exit 1
  fi
  powered="$(timeout 5 adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r' || true)"
  [[ "$powered" == 1 ]] && break
  sleep 2
done
if [[ "$powered" != 1 ]]; then
  printf 'Emulator did not complete boot by the deadline.\n' >&2
  tail -n 80 "$logs" >&2
  exit 1
fi
adb shell input keyevent 82
# Scope: the hosted emulator, never the user's phone. ADB uses the host
# transport. Isolate the guest with airplane mode and explicitly disable
# Wi-Fi (which can normally be allowed even in airplane mode) and data.
# Disable Android's remembered Wi-Fi airplane-mode exception on this
# disposable AVD, so a late-starting radio service cannot re-enable it.
timeout 8 adb shell settings put global airplane_mode_toggleable_radios bluetooth,nfc
timeout 8 adb shell cmd connectivity airplane-mode enable
verify_guest_offline() {
  local mode default_network wifi
  mode="$(timeout 6 adb shell settings get global airplane_mode_on | tr -d '\r')"
  default_network="$(timeout 6 adb shell dumpsys connectivity |
    tr -d '\r' | sed -nE 's/^[[:space:]]*Active default network:[[:space:]]*(.*)$/\1/p' | head -n 1)"
  wifi="$(timeout 6 adb shell cmd wifi status | tr -d '\r' || true)"
  printf 'airplane_mode=%s active_default_network=%s wifi=%s\n' "$mode" \
    "${default_network:-unreported}" "${wifi%%$'\n'*}"
  [[ "$mode" == 1 && "$default_network" =~ ^(none|null)$ && "$wifi" == 'Wifi is disabled'* ]]
}
offline=0
for n in {1..25}; do
  if ((offline == 0)); then
    timeout 8 adb shell cmd wifi set-wifi-enabled disabled || true
    timeout 8 adb shell svc data disable || true
  fi
  if verify_guest_offline > "$out/network-state.txt"; then
    offline=$((offline + 1))
    ((offline >= 3)) && break
  else
    offline=0
  fi
  sleep 1
done
cat "$out/network-state.txt"
[[ "$offline" == 3 ]]
adb install -t android/app/build/verified/NOEMA-0.25.0-android-test-x86_64.apk
adb shell "run-as $pkg mkdir -p files"
adb shell "run-as $pkg touch files/noema-native-smoke-enabled"
printf '%s\n' "$smoke_seed" | adb shell -T "run-as $pkg sh -c 'cat > files/noema-native-smoke-seed'"

adb shell am start -W -n "$pkg/com.shamelesabyss.noema.android.MainActivity" | tee "$out/activity.txt"
grep -q 'Status: ok' "$out/activity.txt"

wait_for_marker() {
  local expected="$1" proof=""
  for n in {1..45}; do
    proof="$(adb shell "run-as $pkg cat files/noema-native-smoke-receipt" 2>/dev/null | tr -d '\r' || true)"
    if [[ "$proof" == "$expected" || "$proof" == "$expected "* ]]; then
      printf '%s\n' "$proof"
      return
    fi
    sleep 1
  done
  printf 'Missing native render receipt %s; saw %s\n' "$expected" "$proof" >&2
  return 1
}

wait_for_input_ready() {
  local deadline=$((SECONDS + 30)) ready_samples=0 dump="$out/window-input-ready.txt"
  while ((SECONDS < deadline)); do
    if timeout 5 adb shell dumpsys window windows > "$dump" 2>&1 &&
       awk -v pkg="$pkg" '
         /Window[[:space:]]+#[0-9]+:?[[:space:]]+Window\{/ {
           app = index($0, pkg "/") && /MainActivity/
           if (index($0, pkg) && /Splash Screen|Starting Window|SnapshotStartingWindow|Starting[[:space:]]/) starting = 1
         }
         app && /mViewVisibility=0x0/ && /mObscured=false/ { visible = 1 }
         app && /Surface: shown=true/ && /mDrawState=HAS_DRAWN/ { drawn = 1 }
         END { exit !(visible && drawn && !starting) }
       ' "$dump"; then
      ready_samples=$((ready_samples + 1))
      if ((ready_samples == 2)); then
        printf 'MainActivity drawn and unobscured; no starting window on two consecutive samples.\n' |
          tee "$out/input-ready.txt"
        return 0
      fi
    else
      ready_samples=0
    fi
    sleep 0.5
  done
  printf 'MainActivity did not become input-ready before the deadline.\n' >&2
  grep -E 'MainActivity}|mViewVisibility=|mDrawState=|Splash Screen|Starting Window|SnapshotStartingWindow' "$dump" >&2 || true
  return 1
}

wait_for_marker hub-rendered >/dev/null
wait_for_input_ready
read -r _ x y _ _ < <(wait_for_marker hub-rendered)
adb exec-out screencap -p > "$out/hub.png"
read -r ox oy < <(adb shell "run-as $pkg cat files/noema-native-smoke-origin" | tr -d '\r'; echo)
[[ "$x" =~ ^[0-9]+$ && "$y" =~ ^[0-9]+$ && "$ox" =~ ^[0-9]+$ && "$oy" =~ ^[0-9]+$ ]]
adb shell input motionevent DOWN "$((x + ox))" "$((y + oy))"
sleep 0.25
adb shell input motionevent UP "$((x + ox))" "$((y + oy))"
read -r rendered cx cy distance < <(wait_for_marker aetherium-rendered | tee "$out/native-render.txt")
[[ "$rendered" == aetherium-rendered && "$cx" =~ ^[0-9]+$ && "$cy" =~ ^[0-9]+$ && "$distance" =~ ^[0-9]+$ ]]
adb exec-out screencap -p > "$out/aetherium.png"
# Stop treating camera-local sightings/chorus as evidence of an ecosystem.
# Native autosaves publish atomically every 12 simulated seconds; use two
# consecutive checkpoints produced while the UI sits untouched.
failed=0
world=
for i in {1..70}; do
  if ((contrast && i % 5 == 1)); then
    verify_guest_offline >> "$out/network-state-during.txt" || {
      timeout 8 adb shell dumpsys connectivity > "$out/network-qualification-failure.txt" || true
      exit 1
    }
  fi
  world="$(timeout 5 adb shell "run-as $pkg find files -name biosphere-v1.previous.json -type f" |
    tr -d '\r' || true)"
  [[ "$world" =~ ^files/[A-Za-z0-9_./-]+/biosphere-v1[.]previous[.]json$ ]] && break
  sleep 1
done
if [[ "$world" =~ ^files/[A-Za-z0-9_./-]+/biosphere-v1[.]previous[.]json$ ]]; then
  if ! { timeout 8 adb exec-out run-as "$pkg" cat "$world" > "$out/wilds-early.json" &&
         timeout 8 adb exec-out run-as "$pkg" cat "${world%/*}/biosphere-v1.json" > "$out/wilds-late.json" &&
         python3 android/verify-wilds-progress.py "$out/wilds-early.json" "$out/wilds-late.json" |
           tee "$out/wilds-progress.json" &&
         python3 -c 'import json,sys; assert json.load(open(sys.argv[1]))["seed"] == int(sys.argv[2])' "$out/wilds-progress.json" "$smoke_seed"; }; then
    failed=1
  fi
else
  printf 'No second native autosave appeared during offline observation.\n' >&2
  failed=1
fi
# The independent contrast world only needs two native checkpoints. Leave the
# complete long soak, gesture, Journal and cold-resume gate to the primary.
if ((contrast)); then
  verify_guest_offline | tee "$out/network-state-after.txt" || {
    timeout 8 adb shell dumpsys connectivity > "$out/network-qualification-failure.txt" || true
    exit 1
  }
  ((failed == 0)) || exit "$failed"
  adb exec-out screencap -p > "$out/living-jar.png"
  python3 android/verify-wilds-progress.py --compare-seeds \
    "$primary_out/wilds-early.json" "$out/wilds-early.json" | tee "$out/wilds-seed-contrast.json"
  exit 0
fi

adb exec-out screencap -p > "$out/living-jar.png"
# Optional app-calculated levels from the actual callback, not a microphone
# reading, speaker proof, or a condition of this ecology smoke test.
if ! timeout 6 adb exec-out run-as "$pkg" cat files/noema-native-smoke-audio \
    > "$out/wilds-audio-probe.txt" 2>/dev/null; then
  printf 'Native audio callback evidence unavailable (physical playback unmeasured).\n' > "$out/wilds-audio-probe.txt"
fi
# Refresh the app surface offset before a gesture in gameplay coordinates.
read -r ox oy < <(adb shell "run-as $pkg cat files/noema-native-smoke-origin" | tr -d '\r'; echo)
# Lift higher in the viewport to avoid a bottom control or its touch overlay.
adb shell input touchscreen draganddrop "$((cx + ox))" "$((cy + oy))" "$((cx + ox + distance))" "$((cy + oy))" 950
if ! wait_for_marker touch-camera-drag | tee "$out/touch-navigation.txt"; then
  failed=1
fi
adb exec-out screencap -p > "$out/aetherium-after-drag.png"
# Android adjusts STREAM_MUSIC; this probes key dispatch, not audible output.
music_index() {
  adb shell media volume --stream 3 --get 2>/dev/null | tr -d '\r' |
    sed -nE 's/.*volume is ([0-9]+) in range.*/\1/p'
}
adb shell media volume --stream 3 --set 5 >/dev/null 2>&1 || true
before="$(music_index || true)"
adb shell input keyevent KEYCODE_VOLUME_DOWN
sleep 1
after_down="$(music_index || true)"
adb shell input keyevent KEYCODE_VOLUME_UP
sleep 1
after_up="$(music_index || true)"
printf 'music_index_before=%s after_down=%s after_up=%s\n' "$before" "$after_down" "$after_up" |
  tee "$out/media-volume.txt"
if [[ $before =~ ^[0-9]+$ && $after_down =~ ^[0-9]+$ && $after_up =~ ^[0-9]+$ ]] &&
   ((after_down < before && after_up > after_down)); then
  printf 'Media volume key dispatch verified.\n' >> "$out/media-volume.txt"
else
  printf 'Media volume key dispatch not verified on hosted Android.\n' >> "$out/media-volume.txt"
fi
# Extend the same real user route beyond typical founder lifespan; record
# what happens without requiring a predetermined number of births or kills.
if [[ "$failed" == 0 && -s "$out/wilds-early.json" ]]; then
  deadline=$((SECONDS + 250))
  reached=0
  next_sample=48
  soak_samples=()
  while ((SECONDS < deadline)); do
    verify_guest_offline >> "$out/network-state-during.txt" || {
      timeout 8 adb shell dumpsys connectivity > "$out/network-qualification-failure.txt" || true
      exit 1
    }
    if timeout 8 adb exec-out run-as "$pkg" cat "${world%/*}/biosphere-v1.json" > "$out/wilds-soak.json"; then
      seconds="$(python3 -c 'import sys, json; print(int(json.loads(json.load(open(sys.argv[1]))["state"]["life"])["elapsed"]))' "$out/wilds-soak.json" 2>/dev/null || true)"
      if [[ "$seconds" =~ ^[0-9]+$ ]] && ((seconds >= 162)); then
        reached=1
        break
      elif [[ "$seconds" =~ ^[0-9]+$ ]] && ((seconds >= next_sample)); then
        snapshot="$out/wilds-soak-${seconds}s.json"
        cp "$out/wilds-soak.json" "$snapshot"
        soak_samples+=("$snapshot")
        next_sample=$((seconds + 24))
      fi
    fi
    sleep 5
  done
  if [[ -s "$out/wilds-soak.json" ]]; then
    python3 scripts/observe_wilds_checkpoints.py "$out/wilds-early.json" "$out/wilds-late.json" \
      "${soak_samples[@]}" "$out/wilds-soak.json" \
      > "$out/wilds-soak-summary.json"
  fi
  echo "Observed at least 162 simulated seconds: $reached. Phone frame cadence and audible sound unmeasured." \
    | tee "$out/wilds-soak-scope.txt"
fi

# Verify the persistent user route: stop the process without clearing data,
# reopen the same APK, tap Resume Last Ecosystem, and read a fresh checkpoint.
if [[ "$failed" == 0 ]]; then
  checkpoint="${world%/*}/biosphere-v1.json"
  old_pid="$(adb shell pidof "$pkg" | tr -d '\r')"
  adb shell am force-stop "$pkg"
  [[ -z "$(adb shell pidof "$pkg" | tr -d '\r' || true)" ]]
  timeout 8 adb exec-out run-as "$pkg" cat "$checkpoint" > "$out/wilds-pre-restart.json"
  adb shell "run-as $pkg rm -f files/noema-native-smoke-receipt files/noema-native-smoke-journal files/noema-native-smoke-journal-viewport"
  adb shell am start -W -n "$pkg/com.shamelesabyss.noema.android.MainActivity" |
    tee "$out/resume-activity.txt"
  grep -q 'Status: ok' "$out/resume-activity.txt"
  wait_for_marker hub-rendered >/dev/null
  wait_for_input_ready
  read -r _ _ _ rx ry < <(wait_for_marker hub-rendered)
  read -r ox oy < <(adb shell "run-as $pkg cat files/noema-native-smoke-origin" | tr -d '\r'; echo)
  [[ "$rx" =~ ^[0-9]+$ && "$ry" =~ ^[0-9]+$ && "$ox" =~ ^[0-9]+$ && "$oy" =~ ^[0-9]+$ ]]
  new_pid="$(adb shell pidof "$pkg" | tr -d '\r')"
  [[ "$new_pid" =~ ^[0-9]+$ && "$new_pid" != "$old_pid" ]]
  adb shell input motionevent DOWN "$((rx + ox))" "$((ry + oy))"
  sleep 0.25
  adb shell input motionevent UP "$((rx + ox))" "$((ry + oy))"
  wait_for_marker aetherium-rendered > "$out/resume-render.txt"
  deadline=$((SECONDS + 45))
  while ((SECONDS < deadline)); do
    if timeout 8 adb exec-out run-as "$pkg" cat "$checkpoint" > "$out/wilds-post-restart.json" &&
      ! cmp -s "$out/wilds-pre-restart.json" "$out/wilds-post-restart.json"; then
      break
    fi
    sleep 2
  done
  python3 scripts/observe_wilds_checkpoints.py --verify-resume \
    "$out/wilds-pre-restart.json" "$out/wilds-post-restart.json" |
    tee "$out/wilds-resume-summary.json"
fi
# Observe actual food payments across authoritative save receipts, not intent.
if [[ "$failed" == 0 ]]; then
  diet_frames=("$out/wilds-early.json" "$out/wilds-late.json")
  for f in "$out"/wilds-soak-*s.json "$out/wilds-pre-restart.json" "$out/wilds-post-restart.json"; do
    [[ ! -s "$f" ]] || diet_frames+=("$f")
  done
  python3 scripts/observe_wilds_diets.py "${diet_frames[@]}" > "$out/wilds-diet-evidence.json"
fi
# Ensure the real runtime observation did not silently return online.
verify_guest_offline | tee "$out/network-state-after.txt" || {
  timeout 8 adb shell dumpsys connectivity > "$out/network-qualification-failure.txt" || true
  exit 1
}
adb shell pidof "$pkg" | grep -E '[0-9]+'
python3 - "$out" <<'PY'
import pathlib, sys
d = pathlib.Path(sys.argv[1])
first = (d / "hub.png").read_bytes()
second = (d / "aetherium.png").read_bytes()
assert all(x.startswith(b"\x89PNG\r\n\x1a\n") and len(x) > 4000 for x in (first, second))
third = (d / "aetherium-after-drag.png").read_bytes()
assert third.startswith(b"\x89PNG\r\n\x1a\n") and len(third) > 4000
assert first != second
PY

# Supplemental evidence only, after the main offline and persisted-route checks.
# The app writes current hitbox centers; the commands below send real touches.
capture_journal() {
  local receipt word controls_x controls_y journal_x journal_y origin ox oy status temp xy x y i
  receipt="$(timeout 5 adb shell "run-as $pkg cat files/noema-native-smoke-journal" | tr -d '\r')" || return 1
  read -r word controls_x controls_y journal_x journal_y <<< "$receipt"
  [[ "$word" == open && "$controls_x" =~ ^[0-9]+$ && "$controls_y" =~ ^[0-9]+$ &&
     "$journal_x" =~ ^[0-9]+$ && "$journal_y" =~ ^[0-9]+$ ]] || return 1
  origin="$(timeout 5 adb shell "run-as $pkg cat files/noema-native-smoke-origin" | tr -d '\r')" || return 1
  read -r ox oy <<< "$origin"
  [[ "$ox" =~ ^[0-9]+$ && "$oy" =~ ^[0-9]+$ ]] || return 1
  for xy in controls journal; do
    if [[ $xy == controls ]]; then
      x="$((controls_x + ox))" y="$((controls_y + oy))"
    else
      x="$((journal_x + ox))" y="$((journal_y + oy))"
    fi
    timeout 5 adb shell input motionevent DOWN "$x" "$y" || return 1
    sleep 0.25
    timeout 5 adb shell input motionevent UP "$x" "$y" || return 1
    sleep 1
  done
  for i in {1..5}; do
    status="$(timeout 5 adb shell "run-as $pkg cat files/noema-native-smoke-journal" | tr -d '\r')" || return 1
    if [[ "$status" == 'rendered atlas' || "$status" == 'rendered census' ]]; then
      temp="$out/wilds-journal.png.partial"
      timeout 5 adb exec-out screencap -p > "$temp" || return 1
      python3 -c 'import pathlib,sys; s=pathlib.Path(sys.argv[1]).read_bytes(); assert len(s)>4000 and s.startswith(b"\x89PNG\r\n\x1a\n")' "$temp" || return 1
      mv -- "$temp" "$out/wilds-journal.png" || return 1
      printf '%s\n' "$status"
      return 0
    fi
    sleep 1
  done
  return 1
}
if [[ "$failed" == 0 ]]; then
  # Keep a budget margin under the 11-minute outer smoke timeout.
  { ((SECONDS < 580)) && capture_journal; } > "$out/wilds-journal-scope.txt" ||
    printf 'Journal evidence unavailable; primary smoke result is independent.\n' >> "$out/wilds-journal-scope.txt"
fi

# Supplemental rotation evidence from this disposable AVD, not a physical Fold.
# In each orientation require a native Journal viewport and a guest screenshot.
avd_rotation_setting() {
  timeout 4 adb shell settings get system "$1" | tr -d '\r'
}

capture_journal_orientation() {
  local orientation="$1" png="$2" viewport width height panel
  local until=$((SECONDS + 15))
  while ((SECONDS < until)); do
    viewport="$(timeout 3 adb shell "run-as $pkg cat files/noema-native-smoke-journal-viewport" | tr -d '\r')" ||
      viewport=
    read -r width height panel <<< "$viewport"
    if [[ "$width" =~ ^[1-9][0-9]{0,4}$ && "$height" =~ ^[1-9][0-9]{0,4}$ &&
          "$panel" =~ ^(atlas|census)$ ]] &&
       { { [[ "$orientation" == portrait ]] && ((height > width)); } ||
         { [[ "$orientation" == landscape ]] && ((width > height)); }; }; then
      timeout 4 adb exec-out screencap -p > "$png.partial" || return 1
      if python3 - "$png.partial" "$orientation" <<'PYPNG'
from pathlib import Path
from struct import unpack
import sys

png = Path(sys.argv[1]).read_bytes()
assert len(png) > 4000 and png[:8] == b"\x89PNG\r\n\x1a\n" and png[12:16] == b"IHDR"
width, height = unpack(">II", png[16:24])
assert (height > width) if sys.argv[2] == "portrait" else (width > height)
print(f"guest screenshot: {width}x{height}")
PYPNG
      then
        mv -- "$png.partial" "$png" || return 1
        printf 'native presented %s journal: %sx%s (%s)\n' "$orientation" "$width" "$height" "$panel"
        return 0
      fi
    fi
    sleep 1
  done
  return 1
}

capture_journal_rotation() (
  local initial_auto initial_rotation origin_pid final_pid
  initial_auto="$(avd_rotation_setting accelerometer_rotation)" || return 1
  initial_rotation="$(avd_rotation_setting user_rotation)" || return 1
  [[ "$initial_auto" =~ ^(0|1|null)$ && "$initial_rotation" =~ ^([0-3]|null)$ ]] || return 1
  restore_avd_orientation() {
    local key value ok=0
    for key in user_rotation accelerometer_rotation; do
      value="$initial_rotation"
      [[ "$key" != accelerometer_rotation ]] || value="$initial_auto"
      if [[ "$value" == null ]]; then
        timeout 4 adb shell settings delete system "$key" >/dev/null || ok=1
      else
        timeout 4 adb shell settings put system "$key" "$value" >/dev/null || ok=1
      fi
      [[ "$(avd_rotation_setting "$key")" == "$value" ]] || ok=1
    done
    return "$ok"
  }
  origin_pid="$(timeout 4 adb shell pidof "$pkg" | tr -d '\r')" || return 1
  [[ "$origin_pid" =~ ^[0-9]+$ ]] || return 1
  capture_journal_orientation portrait "$out/wilds-journal-rotation-before.png" || return 1
  trap 'restore_avd_orientation || printf "AVD rotation setting restore could not be verified.\n"' EXIT
  timeout 4 adb shell settings put system accelerometer_rotation 0 || return 1
  timeout 4 adb shell settings put system user_rotation 1 || return 1
  capture_journal_orientation landscape "$out/wilds-journal-landscape.png" || return 1
  timeout 4 adb shell settings put system user_rotation 0 || return 1
  capture_journal_orientation portrait "$out/wilds-journal-rotation-back.png" || return 1
  final_pid="$(timeout 4 adb shell pidof "$pkg" | tr -d '\r')" || return 1
  [[ "$origin_pid" == "$final_pid" ]] || return 1
  restore_avd_orientation || return 1
  trap - EXIT
  printf 'Portrait to landscape to portrait; same native process, AVD settings restored.\n'
)

if [[ "$failed" == 0 && -s "$out/wilds-journal.png" ]]; then
  # Leave ample budget for all three probes and restoring original settings.
  { ((SECONDS < 490)) && capture_journal_rotation; } > "$out/wilds-rotation-scope.txt" ||
    printf 'Hosted rotation evidence incomplete; primary smoke result is independent.\n' >> "$out/wilds-rotation-scope.txt"
fi

exit "$failed"
