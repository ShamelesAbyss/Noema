#!/usr/bin/env python3
"""Exercise the release executable's offline survey and its save isolation."""
import os
from pathlib import Path
import subprocess
import tempfile
import xml.etree.ElementTree as ET


def files(directory):
    names = {"frontier.svg", "districts.tsv", "borders.tsv", "manifest.txt"}
    assert {p.name for p in directory.iterdir()} == names
    return {name: (directory / name).read_bytes() for name in names}


def main():
    exe = Path("target/release/noema.exe" if os.name == "nt" else "target/release/noema").resolve()
    with tempfile.TemporaryDirectory(prefix="noema-frontier-fixture-") as tmp:
        root = Path(tmp)
        profile = root / "isolated-profile"
        profile.mkdir()
        env = dict(os.environ, HOME=str(profile), USERPROFILE=str(profile),
                   APPDATA=str(profile), LOCALAPPDATA=str(profile), XDG_DATA_HOME=str(profile))

        def preview(seed, name, success=True):
            directory = root / name
            result = subprocess.run(
                [str(exe), "--preview-frontier-v1", str(seed), str(directory)],
                cwd=root, env=env, capture_output=True, timeout=20, check=False,
            )
            assert (result.returncode == 0) == success, result
            return directory

        first = preview(41, "world-a")
        original = files(first)
        assert files(preview(41, "world-a-repeat")) == original
        other = files(preview(771, "world-b"))
        assert other["frontier.svg"] != original["frontier.svg"]
        assert other["districts.tsv"] != original["districts.tsv"]
        assert b"status=preview_not_live_world\n" in original["manifest.txt"]
        assert b"eidolith_revision=1d0e71641841c39c2efc0eaaed67ca17fe3d1433\n" in original["manifest.txt"]
        assert len(ET.fromstring(original["frontier.svg"])) >= 64 * 48
        preview(771, first.name, success=False)
        assert files(first) == original
        invalid = preview("not-a-seed", "invalid", success=False)
        assert not invalid.exists()
        assert not list(profile.rglob("*")), "Headless survey wrote to profile"
        print("Deterministic per seed; distinct worlds; existing output and profile untouched.")


if __name__ == "__main__":
    main()
