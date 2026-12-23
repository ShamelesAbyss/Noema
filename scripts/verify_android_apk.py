"""Verify a signed NOEMA ARM64 APK without changing it or installing it."""

import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import struct
import subprocess
import sys
import zipfile

PAGE = 16 * 1024
ELF_HEADER = struct.Struct("<16sHHIQQQIHHHHHH")
PROGRAM_HEADER = struct.Struct("<IIQQQQQQ")
ANDROID_ABI = "arm64-v8a"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def apk_hash(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def signed_digest(text):
    require(re.search(
        r"(?m)^\s*Verified using v(?:2|3(?:\.1)?) scheme .*:\s*true\s*$", text
    ), "APK did not verify using signature scheme v2 or newer")
    digests = re.findall(
        r"(?m)^\s*Signer #\d+ certificate SHA-256 digest:\s*([a-fA-F0-9]{64})\s*$",
        text,
    )
    require(len(digests) == 1, "expected exactly one current APK signer")
    return digests[0].lower()


def read_badging(text):
    fields = re.findall(r"(?m)^package: name='([^']+)' versionCode='(\d+)' versionName='([^']*)'", text)
    require(len(fields) == 1, "aapt2 did not return one package identity")
    abi = re.findall(r"(?m)^native-code:\s*(.+)$", text)
    require(len(abi) == 1 and re.findall(r"'([^']+)'", abi[0]) == [ANDROID_ABI],
            "aapt2 did not report an ARM64-only APK")
    require(re.search(r"(?m)^launchable-activity: name='[^']+'", text),
            "no launchable Android activity in manifest")
    return fields[0]


def elf_loads(stream, size, name):
    prefix = stream.read(ELF_HEADER.size)
    require(len(prefix) == ELF_HEADER.size, f"{name}: truncated ELF header")
    ident, kind, machine, version, _, offset, _, _, eh_size, entry_size, count, *_ = ELF_HEADER.unpack(prefix)
    require(ident[:7] == b"\x7fELF\x02\x01\x01" and kind == 3 and machine == 183 and version == 1,
            f"{name}: expected little-endian ELF64 AArch64 shared object")
    require(eh_size == ELF_HEADER.size and entry_size == PROGRAM_HEADER.size and
            0 < count < 0xffff and ELF_HEADER.size <= offset and offset + entry_size * count <= size,
            f"{name}: invalid program header table")
    stream.seek(offset)
    loads = []
    for _ in range(count):
        raw = stream.read(entry_size)
        require(len(raw) == entry_size, f"{name}: truncated program header")
        kind, _, file_offset, vaddr, _, filesz, memsz, alignment = PROGRAM_HEADER.unpack(raw)
        if kind != 1:  # PT_LOAD
            continue
        require(alignment >= PAGE and alignment & (alignment - 1) == 0,
                f"{name}: PT_LOAD alignment {alignment:#x} is not 16 KiB compatible")
        require(file_offset % alignment == vaddr % alignment and file_offset + filesz <= size and filesz <= memsz,
                f"{name}: invalid PT_LOAD segment offset or length")
        loads.append(alignment)
    require(loads, f"{name}: no PT_LOAD segments")
    return loads


def inspect_native(apk):
    libraries = []
    with zipfile.ZipFile(apk) as archive:
        entries = archive.infolist()
        require(len({x.filename for x in entries}) == len(entries), "duplicate APK ZIP member")
        for entry in entries:
            name = entry.filename
            if not name.endswith(".so"):
                continue
            parts = PurePosixPath(name).parts
            require(len(parts) == 3 and parts[:2] == ("lib", ANDROID_ABI) and
                    name == "/".join(parts) and "\\" not in name and not entry.is_dir(),
                    f"{name}: native library outside canonical lib/{ANDROID_ABI}")
            require(entry.compress_type == zipfile.ZIP_STORED, f"{name}: compressed native library")
            with archive.open(entry) as stream:
                loads = elf_loads(stream, entry.file_size, name)
            libraries.append({"path": name, "pt_load_count": len(loads),
                              "minimum_pt_load_alignment": min(loads)})
    require(libraries, "no packaged ARM64 ELF shared libraries")
    return sorted(libraries, key=lambda item: item["path"])


def run_sdk(tool, *args):
    result = subprocess.run(
        [tool, *args], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, encoding="utf-8", errors="replace", timeout=120, check=False,
        env={**os.environ, "LC_ALL": "C"},
    )
    require(result.returncode == 0, f"{Path(tool).name} failed ({result.returncode}): {result.stdout.strip()[-900:]}")
    return result.stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("apk", type=Path)
    parser.add_argument("--package", required=True)
    parser.add_argument("--apksigner", required=True)
    parser.add_argument("--zipalign", required=True)
    parser.add_argument("--aapt2", required=True)
    identity = parser.add_mutually_exclusive_group(required=True)
    identity.add_argument("--expected-cert-sha256", help="trusted signer SHA-256; mandatory for upgrades")
    identity.add_argument("--capture-cert", action="store_true", help="explicit first-candidate enrollment only")
    args = parser.parse_args()
    try:
        path = args.apk.resolve(strict=True)
        require(path.is_file(), "APK must be a regular file")
        before = apk_hash(path)
        signer = signed_digest(run_sdk(args.apksigner, "verify", "--verbose", "--print-certs", str(path)))
        if not args.capture_cert:
            expected = args.expected_cert_sha256.replace(":", "").lower()
            require(re.fullmatch(r"[0-9a-f]{64}", expected), "expected signer SHA-256 must be 64 hex digits")
            require(signer == expected, "APK signer does not match trusted certificate")
        package, version_code, version_name = read_badging(run_sdk(args.aapt2, "dump", "badging", str(path)))
        require(package == args.package, f"package mismatch: expected {args.package}, got {package}")
        run_sdk(args.zipalign, "-c", "-P", "16", "-v", "4", str(path))
        libraries = inspect_native(path)
        require(apk_hash(path) == before, "APK changed during qualification")
        print(json.dumps({
            "schema": "noema.android.artifact.v1", "apk": path.name, "sha256": before,
            "package_id": package, "version_code": int(version_code), "version_name": version_name,
            "abi": ANDROID_ABI, "signer_certificate_sha256": signer,
            "signer_identity": "captured-not-pinned" if args.capture_cert else "matched-pin",
            "zip_alignment": PAGE, "libraries": libraries, "runtime_tested": False,
        }, indent=2))
        return 0
    except (OSError, ValueError, struct.error, subprocess.TimeoutExpired, zipfile.BadZipFile) as error:
        print(f"Android artifact not qualified: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
