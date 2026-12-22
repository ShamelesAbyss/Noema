"""Put both platforms' verified public Aeterna evidence in the desktop downloads."""
import argparse
import gzip
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import tarfile
from zipfile import ZIP_DEFLATED, ZipFile

from eidolith_attribution import attribution_files

OS_NAMES = ("Linux", "Windows")
FOLDER = "field-kit"
SAMPLES = {
    "": {"aeterna-garden.png", "thresholds.png", "waymark-trials.json", "aftertone-routes.json",
         "aftertone-voices.wav", "aftertone-panel.png", "chorus-panel.png",
         "chorus-call.wav", "chorus-receipt.json", "aeterna-moonlit-piano.wav", "aeterna-quiet-garden.wav",
         "intervals-listening-atlas.png", "aeterna-validation.json", "aeterna-native-timing.json"},
    "regional": {"regional-control.wav", "regional-companion.wav"},
    "weather": {"dry.wav", "garden.wav", "rain.wav", "wind.wav", "night.wav",
                "rain.png", "wind.png", "night.png"},
    "solo": {"solo.wav", "solo-control.wav", "with-score.wav"},
    "listening": {"still-a.png", "still-b.png", "listening-room.png"},
}


def need(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def collect(evidence, require_launch):
    result = {}
    for os_name in OS_NAMES:
        root = evidence / f"aeterna-{os_name}"
        expected = {f"{folder}/{name}".lstrip("/") for folder, names in SAMPLES.items() for name in names}
        need({p.relative_to(root).as_posix() for p in root.rglob("*") if p.is_file()} == expected,
             f"{os_name}: missing or unexpected field-kit files")
        files = {name: (root / name).read_bytes() for name in sorted(expected)}
        proof = json.loads(files["aeterna-validation.json"])
        need(proof["private_content"] is False, "Only synthetic public field-kit data may be bundled")
        hashes = {
            "aeterna-garden.png": proof["png_sha256"],
            "thresholds.png": proof["thresholds_render"]["sha256"],
            "waymark-trials.json": proof["waymark_trials"]["sha256"],
            **proof["aftertones"]["sha256"],
            **proof["waystone_chorus"]["sha256"],
            "intervals-listening-atlas.png": proof["listening_atlas_sha256"],
            **{n: item["sha256"] for n, item in proof["procedural_pcm"].items()},
        }
        for folder, key in (
            ("regional", "regional_pcm_sha256"), ("weather", "weather_pcm_sha256"),
            ("weather", "weather_png_sha256"), ("solo", "solo_pcm_sha256"),
            ("listening", "listening_png_sha256"),
        ):
            hashes.update({f"{folder}/{name}": sha for name, sha in proof[key].items()})
        need(set(hashes) == expected - {"aeterna-validation.json", "aeterna-native-timing.json"},
             "Proof must cover every recording and image")
        for name, sha in hashes.items():
            need(digest(files[name]) == sha, f"{os_name}: bad verified digest for {name}")
        if require_launch:
            launch = evidence / f"first-launch-{os_name}"
            boot = (launch / "first-launch.json").read_bytes()
            png = (launch / "first-launch.png").read_bytes()
            boot_proof = proof["first_launch"]
            need(digest(png) == boot_proof["sha256"] and
                 json.loads(boot) == {k: v for k, v in boot_proof.items() if k != "sha256"},
                 f"{os_name}: unverified fresh launch evidence")
            files.update({"first-launch/first-launch.json": boot, "first-launch/first-launch.png": png})
        result.update({f"{FOLDER}/{os_name}/{name}": data for name, data in files.items()})
    result[f"{FOLDER}/README.txt"] = (
        "NOEMA // AETERNA FIELD KIT\n\n"
        "Open either platform folder for native screenshots, original synthetic WAV recordings, "
        "and timing and verification records. WAV files play in an ordinary audio player. "
        "They are rendered audio evidence, not recordings of your speaker or microphone. "
        "No personal memories or device recordings are included.\n"
        "Your companion, Garden, and live sound use the desktop app alongside this folder.\n"
    ).encode()
    result[f"{FOLDER}/SHA256SUMS.txt"] = "".join(
        f"{digest(data)}  {name.removeprefix(FOLDER + '/')}\n" for name, data in sorted(result.items())
    ).encode()
    return result


def relative(name):
    p = PurePosixPath(name)
    need(not p.is_absolute() and ".." not in p.parts and "\\" not in name and bool(p.parts),
         f"Unsafe archive path: {name}")
    return p


def windows_bundle(path, payload, attribution):
    tmp = path.with_name(path.name + ".bundling")
    with ZipFile(path) as src, ZipFile(tmp, "w", ZIP_DEFLATED) as dst:
        names = set()
        for record in src.infolist():
            name = relative(record.filename).as_posix()
            need(name not in names and name.split("/")[0] != FOLDER, f"Duplicate file: {name}")
            names.add(name)
            dst.writestr(record, src.read(record))
        executable = src.read("noema.exe")
        for name, data in sorted(payload.items()):
            dst.writestr(name, data)
    with ZipFile(tmp) as check:
        need(check.testzip() is None and check.read("noema.exe") == executable, "Windows integrity")
        for name, data in attribution.items():
            need(name in check.namelist() and check.read(name) == data,
                 f"Windows archive missing exact EIDOLITH attribution: {name}")
        need({n for n in check.namelist() if n.startswith(f"{FOLDER}/")} == set(payload),
             "Incomplete Windows field kit")
        for name, data in payload.items():
            need(check.read(name) == data, name)
    return tmp


def linux_bundle(path, payload, attribution):
    tmp = path.with_name(path.name + ".bundling")
    with tarfile.open(path) as src, tmp.open("wb") as file, \
         gzip.GzipFile(filename="", fileobj=file, mode="wb", mtime=0) as compressed, \
         tarfile.open(fileobj=compressed, mode="w") as dst:
        records = src.getmembers()
        names = {relative(r.name).as_posix() for r in records}
        need(len(names) == len(records), "Duplicate Linux archive entry")
        executable = [r for r in records if relative(r.name).name == "noema"]
        need(len(executable) == 1 and executable[0].isfile() and executable[0].mode & 0o111,
             "Missing executable Linux binary")
        exe = executable[0]
        folder = relative(exe.name).parent
        prefix = "" if folder == PurePosixPath(".") else folder.as_posix() + "/"
        need(not any(n == prefix + FOLDER or n.startswith(prefix + FOLDER + "/") for n in names),
             "Field kit already present")
        for record in records:
            need(record.isfile() or record.isdir(), f"Unsupported tar entry {record.name}")
            dst.addfile(record, src.extractfile(record) if record.isfile() else None)
        original = src.extractfile(exe).read()
        for name, data in sorted(payload.items()):
            record = tarfile.TarInfo(prefix + name)
            record.size = len(data)
            record.mode = 0o644
            dst.addfile(record, io.BytesIO(data))
    with tarfile.open(tmp) as check:
        need(check.getmember(exe.name).mode == exe.mode, "Executable mode changed")
        need(check.extractfile(exe.name).read() == original, "Executable bytes changed")
        for name, data in attribution.items():
            need(prefix + name in check.getnames() and
                 check.extractfile(prefix + name).read() == data,
                 f"Linux archive missing exact EIDOLITH attribution: {name}")
        need({n for n in check.getnames() if n.startswith(prefix + FOLDER + "/")} ==
             {prefix + n for n in payload}, "Incomplete Linux field kit")
        for name, data in payload.items():
            need(check.extractfile(prefix + name).read() == data, name)
    return tmp


def main(evidence, dist, version, require_launch):
    need(not list(dist.glob("*field-kit*.zip")), "Do not publish a separate field-kit ZIP")
    payload = collect(evidence, require_launch)
    windows = dist / f"NOEMA-{version}-windows-x64.zip"
    linux = dist / f"NOEMA-{version}-linux-x64.tar.gz"
    attribution = attribution_files() if require_launch else {}
    staged = [
        (windows_bundle(windows, payload, attribution), windows),
        (linux_bundle(linux, payload, attribution), linux),
    ]
    for tmp, path in staged:
        tmp.replace(path)
        path.with_name(path.name + ".sha256").write_text(
            f"{digest(path.read_bytes())}  {path.name}\n", encoding="ascii")
    print(f"Verified {len(payload)} field-kit files in each desktop archive")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("dist", type=Path)
    parser.add_argument("version")
    parser.add_argument("--historical-fixture", action="store_true",
                        help="Exercise packaging against the v0.14 evidence, for tests only")
    args = parser.parse_args()
    main(args.evidence, args.dist, args.version, not args.historical_fixture)
