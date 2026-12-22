"""Package the already qualified native binary. No user data are inputs."""
import gzip
import hashlib
import io
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tomllib
from zipfile import ZipFile, ZIP_DEFLATED

from eidolith_attribution import ATTRIBUTION_PATH, LICENSE_PATH, attribution_files

version = tomllib.loads(Path("Cargo.toml").read_text("utf-8-sig"))["package"]["version"]
stem = f"NOEMA-{version}"
out = Path("aeterna-release")
out.mkdir()
assets = {
    name: Path(path).read_bytes()
    for name, path in {
        "README.md": "README.md",
        "CHANGELOG.md": "CHANGELOG.md",
        "LICENSE": "LICENSE",
        "RELEASE-NOTES.md": f".github/releases/v{version}.md",
        "docs/AETERNA.md": "docs/AETERNA.md",
        "docs/AETHERIUM.md": "docs/AETHERIUM.md",
        "docs/THRESHOLDS.md": "docs/THRESHOLDS.md",
        "docs/WAYMARKS.md": "docs/WAYMARKS.md",
        "docs/AFTERTONES.md": "docs/AFTERTONES.md",
        "docs/WAYSTONE-CHORUS.md": "docs/WAYSTONE-CHORUS.md",
        "docs/AETERNA-LEDGER.md": "docs/AETERNA-LEDGER.md",
        "assets/screenshots/v0.10.0-moonlit-garden.png": "assets/screenshots/v0.10.0-moonlit-garden.png",
    }.items()
}
win = os.name == "nt"
ext = ".exe" if win else ""
native = Path(sys.argv[1]).read_bytes()
lab = Path(f"target/release/noema-lab{ext}").read_bytes()
assets.update({f"noema{ext}": native, f"noema-lab{ext}": lab})
attribution = attribution_files()
expected_notice = attribution[ATTRIBUTION_PATH] + attribution[LICENSE_PATH]
embedded_notice = subprocess.check_output(
    [str(Path(sys.argv[1]).resolve()), "--licenses"], timeout=30
)
if embedded_notice != expected_notice:
    raise ValueError("Selected NOEMA executable does not expose its bundled EIDOLITH license")
assets.update(attribution)
if win:
    for data in (native, lab):
        off = int.from_bytes(data[60:64], "little")
        assert data[:2] == b"MZ" and data[off: off+6] == b"PE\0\0\x64\x86"
    with ZipFile(out / f"{stem}-windows-x64.zip", "w", ZIP_DEFLATED) as package:
        for name, data in sorted(assets.items()):
            package.writestr(name, data)
    with ZipFile(out / f"{stem}-windows-x64.zip") as package:
        assert package.testzip() is None and package.read("noema.exe") == native
    shutil.copyfile(sys.argv[1], out / f"{stem}-windows-x64.exe")
else:
    for data in (native, lab):
        assert data[:5] == b"\x7fELF\x02" and data[18:20] == b"\x3e\0"
    with (out / f"{stem}-linux-x64.tar.gz").open("wb") as f, gzip.GzipFile(filename="", fileobj=f, mode="wb", mtime=0) as raw, tarfile.open(fileobj=raw, mode="w") as package:
        for name, data in sorted(assets.items()):
            info = tarfile.TarInfo(name)
            info.mode = 0o755 if name in ("noema", "noema-lab") else 0o644
            info.size = len(data)
            package.addfile(info, io.BytesIO(data))
    with tarfile.open(out / f"{stem}-linux-x64.tar.gz") as package:
        assert package.extractfile("noema").read() == native
    with ZipFile(out / f"{stem}-chromium-extension.zip", "w", ZIP_DEFLATED) as package:
        for path in sorted(Path("extension").rglob("*")):
            if path.is_file():
                package.write(path, path.relative_to("extension").as_posix())
        package.writestr("LICENSE", assets["LICENSE"])
        package.writestr("RELEASE-NOTES.md", assets["RELEASE-NOTES.md"])


for path in sorted(out.iterdir()):
    path.with_name(path.name + ".sha256").write_text(
        f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n", encoding="ascii"
    )
