#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME to pinned NDK 28.2.13676358}"
: "${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK root}"
python3 android/prepare-bridge.py
out="$PWD/android/app/build/generated/noema-jni"
cargo ndk --target arm64-v8a --platform 26 --output-dir "$out" \
  --link-libcxx-shared build --locked --release --lib
gradle -p android --no-daemon :app:assembleDebug
apk="$PWD/android/app/build/outputs/apk/debug/app-debug.apk"
tools="$ANDROID_HOME/build-tools/35.0.0"
readelf="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf"
"$tools/zipalign" -c -P 16 -v 4 "$apk"
"$tools/apksigner" verify --verbose --print-certs "$apk"
"$tools/aapt" dump badging "$apk" | tee /dev/stderr | grep -E "^native-code: 'arm64-v8a'[[:space:]]*$"
main_so="$out/arm64-v8a/libnoema_android.so"
nm="$(dirname "$readelf")/llvm-nm"
"$nm" -D --defined-only "$main_so" >"$out/exports.txt"
grep -E ' [TW] JNI_OnLoad$' "$out/exports.txt"
grep -E ' [TW] quad_main$' "$out/exports.txt"
grep -E ' [TW] Java_com_shamelesabyss_noema_android_MainActivity_configureNative$' "$out/exports.txt"
grep -E ' [TW] Java_quad_1native_QuadNative_activityOnCreate$' "$out/exports.txt"
python3 - "$apk" "$readelf" <<'PY'
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import zipfile

apk, readelf = sys.argv[1:]
with zipfile.ZipFile(apk) as archive, TemporaryDirectory() as scratch:
    libs = [name for name in archive.namelist() if name.startswith("lib/") and name.endswith(".so")]
    assert "lib/arm64-v8a/libnoema_android.so" in libs
    for name in libs:
        assert name.startswith("lib/arm64-v8a/"), name
        target = Path(scratch) / Path(name).name
        target.write_bytes(archive.read(name))
        header = subprocess.check_output([readelf, "-h", str(target)], text=True)
        assert "AArch64" in header, (name, header)
        segments = subprocess.check_output([readelf, "-lW", str(target)], text=True)
        alignment = [int(line.split()[-1], 16) for line in segments.splitlines() if line.strip().startswith("LOAD ")]
        assert alignment and all(value >= 16384 for value in alignment), (name, alignment)
        if name.endswith("/libnoema_android.so"):
            dynamic = subprocess.check_output([readelf, "-d", str(target)], text=True)
            if "libc++_shared.so" in dynamic:
                assert "lib/arm64-v8a/libc++_shared.so" in libs
        print(f"{name}: AArch64, {len(alignment)} x ≥16 KiB LOAD")
PY
mkdir -p android/app/build/verified
cp "$apk" android/app/build/verified/NOEMA-0.24.0-android-test-arm64.apk
(
    cd android/app/build/verified
    sha256sum NOEMA-0.24.0-android-test-arm64.apk >SHA256SUMS.txt
)
