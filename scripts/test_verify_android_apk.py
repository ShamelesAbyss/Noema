"""Synthetic regression tests for the Android artifact gate; no SDK required."""

import io
import unittest
import warnings
import zipfile

from verify_android_apk import (
    ELF_HEADER, PROGRAM_HEADER, elf_loads, inspect_native, read_badging, signed_digest,
)


def make_elf(*, alignment=16384, machine=183, vaddr=0, segment_kind=1):
    hdr = ELF_HEADER.pack(b"\x7fELF\x02\x01\x01" + bytes(9), 3, machine, 1, 0,
                          ELF_HEADER.size, 0, 0, ELF_HEADER.size, PROGRAM_HEADER.size,
                          1, 0, 0, 0)
    entry = PROGRAM_HEADER.pack(segment_kind, 5, 0, vaddr, 0, 0, 0, alignment)
    return hdr + entry


def make_apk(entries, compression=zipfile.ZIP_STORED):
    output = io.BytesIO()
    with warnings.catch_warnings(), zipfile.ZipFile(output, "w", compression) as archive:
        warnings.simplefilter("ignore", UserWarning)  # duplicates are deliberately tested
        for name, data in entries:
            archive.writestr(name, data)
    output.seek(0)
    return output


class ArtifactQualificationTests(unittest.TestCase):
    def test_arm64_native_archive(self):
        apk = make_apk([("lib/arm64-v8a/libnoema.so", make_elf(alignment=65536)),
                        ("lib/arm64-v8a/libaudio.so", make_elf())])
        self.assertEqual(inspect_native(apk), [
            {"path": "lib/arm64-v8a/libaudio.so", "pt_load_count": 1,
             "minimum_pt_load_alignment": 16384},
            {"path": "lib/arm64-v8a/libnoema.so", "pt_load_count": 1,
             "minimum_pt_load_alignment": 65536},
        ])

    def test_reject_wrong_machine_page_alignment_or_missing_loads(self):
        for changes in ({"alignment": 4096}, {"alignment": 20000},
                        {"machine": 62}, {"vaddr": 4096}, {"segment_kind": 2}):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                blob = make_elf(**changes)
                elf_loads(io.BytesIO(blob), len(blob), "fixture.so")

    def test_reject_truncated_program_header(self):
        data = make_elf()[:-1]
        with self.assertRaisesRegex(ValueError, "program header"):
            elf_loads(io.BytesIO(data), len(data), "fixture.so")

    def test_reject_malformed_archive(self):
        e = make_elf()
        for entries, compression in (
            ([], zipfile.ZIP_STORED),
            ([("lib/x86_64/libnoema.so", e)], zipfile.ZIP_STORED),
            ([("lib/arm64-v8a/libnoema.so", e)], zipfile.ZIP_DEFLATED),
            ([("lib/arm64-v8a/libnoema.so", e)] * 2, zipfile.ZIP_STORED),
        ):
            with self.assertRaises(ValueError):
                inspect_native(make_apk(entries, compression))

    def test_scheme_and_single_signer(self):
        status = "Verified using v2 scheme (APK Signature Scheme v2): true\n"
        signer = "Signer #1 certificate SHA-256 digest: " + "A" * 64
        self.assertEqual(signed_digest(status + signer), "a" * 64)
        for invalid in (signer, status, status + signer + "\n" + signer.replace("#1", "#2")):
            with self.assertRaises(ValueError):
                signed_digest(invalid)

    def test_badging_requires_arm64_identity_and_launchable_activity(self):
        valid = ("package: name='org.noema.android.qa' versionCode='1' versionName='0.24.0-qa'\n"
                 "native-code: 'arm64-v8a'\nlaunchable-activity: name='org.noema.android.Main'\n")
        self.assertEqual(read_badging(valid), ("org.noema.android.qa", "1", "0.24.0-qa"))
        for broken in (valid.replace("'arm64-v8a'", "'arm64-v8a' 'x86_64'"),
                       valid.split("launchable-activity:")[0], ""):
            with self.assertRaises(ValueError):
                read_badging(broken)


if __name__ == "__main__":
    unittest.main()
