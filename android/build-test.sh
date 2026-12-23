#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME to pinned NDK 28.2.13676358}"
: "${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK root}"
abi="${NOEMA_ANDROID_ABI:-arm64-v8a}"
case "$abi" in
  arm64-v8a|x86_64) ;;
  *) echo "Unknown Android test ABI: $abi" >&2; exit 2 ;;
esac
python3 android/prepare-bridge.py
out="$PWD/android/app/build/generated/noema-jni"
revision="$(git rev-parse --short=8 HEAD)"
NOEMA_ANDROID_REVISION="$revision" cargo ndk --target "$abi" --platform 26 --output-dir "$out" \
  --link-libcxx-shared build --locked --release --lib
kind="${NOEMA_ANDROID_BUILD_TYPE:-debug}"
case "$kind" in
  debug) task=:app:assembleDebug ;;
  release) task=:app:assembleRelease ;;
  *) echo "Unsupported Android build type: $kind" >&2; exit 2 ;;
esac
gradle -p android --no-daemon "-PnoemaAbi=$abi" "-PnoemaRevision=$revision" "$task"
apk="$PWD/android/app/build/outputs/apk/$kind/app-$kind.apk"
tools="$ANDROID_HOME/build-tools/35.0.0"
readelf="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf"
"$tools/zipalign" -c -P 16 -v 4 "$apk"
"$tools/apksigner" verify --verbose --print-certs "$apk"
"$tools/aapt" dump badging "$apk" | tee /dev/stderr | grep -E "^native-code: '$abi'[[:space:]]*$"
main_so="$out/$abi/libnoema_android.so"
nm="$(dirname "$readelf")/llvm-nm"
"$nm" -D --defined-only "$main_so" >"$out/exports.txt"
grep -E ' [TW] JNI_OnLoad$' "$out/exports.txt"
grep -E ' [TW] quad_main$' "$out/exports.txt"
grep -E ' [TW] Java_com_shamelesabyss_noema_android_MainActivity_configureNative$' "$out/exports.txt"
grep -E ' [TW] Java_quad_1native_QuadNative_activityOnCreate$' "$out/exports.txt"
python3 - "$apk" "$readelf" "$abi" <<'PY'
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import zipfile

apk, readelf, abi = sys.argv[1:]
machine = "AArch64" if abi == "arm64-v8a" else "X86-64"
with zipfile.ZipFile(apk) as archive, TemporaryDirectory() as scratch:
    libs = [name for name in archive.namelist() if name.startswith("lib/") and name.endswith(".so")]
    assert f"lib/{abi}/libnoema_android.so" in libs
    for name in libs:
        assert name.startswith(f"lib/{abi}/"), name
        target = Path(scratch) / Path(name).name
        target.write_bytes(archive.read(name))
        header = subprocess.check_output([readelf, "-h", str(target)], text=True)
        assert machine in header, (name, header)
        segments = subprocess.check_output([readelf, "-lW", str(target)], text=True)
        alignment = [int(line.split()[-1], 16) for line in segments.splitlines() if line.strip().startswith("LOAD ")]
        assert alignment and all(value >= (16384 if abi == "arm64-v8a" else 4096) for value in alignment), (name, alignment)
        if name.endswith("/libnoema_android.so"):
            dynamic = subprocess.check_output([readelf, "-d", str(target)], text=True)
            if "libc++_shared.so" in dynamic:
                assert f"lib/{abi}/libc++_shared.so" in libs
        print(f"{name}: {machine}, LOAD alignment {alignment}")
PY
mkdir -p android/app/build/verified
filename="NOEMA-0.25.0-android-test-${abi}.apk"
if [[ "$abi" == "arm64-v8a" ]]; then filename="NOEMA-0.25.0-android-test-arm64.apk"; fi
cp "$apk" "android/app/build/verified/$filename"
(
    cd android/app/build/verified
    sha256sum "$filename" >SHA256SUMS.txt
)
