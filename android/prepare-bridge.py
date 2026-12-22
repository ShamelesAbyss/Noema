"""Stage exact Miniquad 0.4.11 Java JNI bridge files for the Android build."""

from hashlib import sha256
from pathlib import Path
from urllib.request import urlopen

PIN = "4f13d4a70caf6a8cbf0187a95461658e7812b566"
BASE = f"https://raw.githubusercontent.com/not-fl3/miniquad/{PIN}/"
HASHES = {
    "java/MainActivity.java": "4768d14e5e9b4c1538ac7cc51fb7299ca76fdebc87e1528e6f8b723331e4de0a",
    "java/QuadNative.java": "a6f984cd63168472342c5d264233c69963d29608e5d56a1665b945af131196be",
    "LICENSE-MIT": "842d0651791c9e346001b2f0ed5594652ada7ea020a5b6a43074a9e5f5f0d3a5",
    "LICENSE-APACHE": "a60eea817514531668d7e00765731449fe14d059d3249e0bc93b36de45f759f2",
}
OUTPUT = Path(__file__).resolve().parent / "app/build/generated"


def exact(source, old, new):
    if source.count(old) != 1:
        raise ValueError(f"Unexpected pinned Java source: {old!r}")
    return source.replace(old, new)


def read_exact(name):
    with urlopen(BASE + name, timeout=20) as response:
        data = response.read(30_001)
    if len(data) > 30_000 or sha256(data).hexdigest() != HASHES[name]:
        raise ValueError(f"Miniquad source digest mismatch for {name}")
    return data


def write(name, data):
    output = OUTPUT / name
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(data)


def main():
    pinned = {path: read_exact(path) for path in HASHES}
    source = pinned["java/MainActivity.java"].decode("utf-8")
    source = exact(source, "TARGET_PACKAGE_NAME", "com.shamelesabyss.noema.android")
    source = exact(source, "LIBRARY_NAME", "noema_android")
    source = exact(
        source, "    private QuadSurface view;",
        """    private native boolean configureNative(String files);
    private native void setNativeForeground(boolean foreground);
    private boolean noemaReady;
    private QuadSurface view;""",
    )
    source = exact(
        source, "        this.requestWindowFeature(Window.FEATURE_NO_TITLE);",
        """        this.requestWindowFeature(Window.FEATURE_NO_TITLE);
        java.io.File files = getFilesDir();
        noemaReady = files != null && configureNative(files.getAbsolutePath());
        if (!noemaReady) {
            android.widget.TextView error = new android.widget.TextView(this);
            error.setText("NOEMA could not start: app-private storage is unavailable.");
            error.setPadding(24, 24, 24, 24);
            setContentView(error);
            return;
        }""",
    )
    for phase in ("OnResume", "OnPause", "OnDestroy"):
        callback = f"QuadNative.activity{phase}();"
        source = exact(source, callback, "if (noemaReady) " + callback)
    source = exact(
        source, "if (noemaReady) QuadNative.activityOnResume();",
        "if (noemaReady) { setNativeForeground(true); QuadNative.activityOnResume(); }",
    )
    source = exact(
        source, "        super.onPause();",
        "        if (noemaReady) setNativeForeground(false);\n        super.onPause();",
    )
    source = exact(
        source, "        super.onBackPressed();",
        """        // Keep the task and open profile alive instead of abruptly destroying
        // the paired renderer. In-app controls handle modal dismissal and saving.
        if (noemaReady) {
            moveTaskToBack(true);
        } else {
            super.onBackPressed();
        }""",
    )
    write("noema-java/com/shamelesabyss/noema/android/MainActivity.java",
          source.encode("utf-8"))
    write("noema-java/quad_native/QuadNative.java", pinned["java/QuadNative.java"])
    for name in ("LICENSE-MIT", "LICENSE-APACHE"):
        write(f"noema-assets/third-party/miniquad/{name}", pinned[name])
    source_repo = Path(__file__).resolve().parent.parent / "third-party/eidolith"
    for name in ("ATTRIBUTION.md", "LICENSE"):
        write(f"noema-assets/third-party/eidolith/{name}", (source_repo / name).read_bytes())


if __name__ == "__main__":
    main()
