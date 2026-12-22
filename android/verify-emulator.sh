#!/usr/bin/env bash
# Synthetic x86_64 hosted smoke only. No ADB or USB debugging on user devices.
set -euo pipefail
cd "$(dirname "$0")/.."
pkg=com.shamelesabyss.noema.android
out=android/app/build/emulator-evidence
mkdir -p "$out"
sdk="$ANDROID_HOME"
export PATH="$sdk/platform-tools:$sdk/emulator:$PATH"
logs="$out/emulator.log"
system_image='system-images;android-35;google_apis;x86_64'
printf 'no\n' | timeout 45 "$sdk/cmdline-tools/latest/bin/avdmanager" create avd --force --name noema-ci --package "$system_image"
emulator -accel-check
emulator -avd noema-ci -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect >"$logs" 2>&1 &
emulator_pid=$!
cleanup() {
  timeout 12 adb exec-out screencap -p > "$out/last-screen.png" 2>/dev/null || true
  timeout 12 adb logcat -d -s AndroidRuntime SAPP libc DEBUG > "$out/native-log.txt" 2>&1 || true
  timeout 10 adb emu kill >/dev/null 2>&1 || true
  kill "$emulator_pid" 2>/dev/null || true
}
trap cleanup EXIT
timeout 160 adb wait-for-device
for i in {1..75}; do
  powered="$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')"
  [[ "$powered" == 1 ]] && break
  sleep 2
done
[[ "$powered" == 1 ]]
adb shell input keyevent 82
adb install -t android/app/build/verified/NOEMA-0.24.0-android-test-x86_64.apk
adb shell "run-as $pkg mkdir -p files"
adb shell "run-as $pkg touch files/noema-native-smoke-enabled"
adb shell am start -W -n "$pkg/.MainActivity" | tee "$out/activity.txt"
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
read -r _ x y < <(wait_for_marker hub-rendered)
adb exec-out screencap -p > "$out/hub.png"
read -r ox oy < <(adb shell "run-as $pkg cat files/noema-native-smoke-origin" | tr -d '\r'; echo)
[[ "$x" =~ ^[0-9]+$ && "$y" =~ ^[0-9]+$ && "$ox" =~ ^[0-9]+$ && "$oy" =~ ^[0-9]+$ ]]
adb shell input tap "$((x + ox))" "$((y + oy))"
wait_for_marker aetherium-rendered | tee "$out/native-render.txt"
adb exec-out screencap -p > "$out/aetherium.png"
adb shell pidof "$pkg" | grep -E '[0-9]+'
python3 - "$out" <<'PY'
import pathlib, sys
d = pathlib.Path(sys.argv[1])
first = (d / "hub.png").read_bytes()
second = (d / "aetherium.png").read_bytes()
assert all(x.startswith(b"\x89PNG\r\n\x1a\n") and len(x) > 4000 for x in (first, second))
assert first != second
PY
