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
        source,
        "    public boolean onKey(View v, int keyCode, KeyEvent event) {",
        """    public boolean onKey(View v, int keyCode, KeyEvent event) {
        // Leave hardware volume keys to Activity/PhoneWindow and the system panel.
        // Miniquad otherwise consumes every key, including volume keys.
        if (keyCode == KeyEvent.KEYCODE_VOLUME_UP
                || keyCode == KeyEvent.KEYCODE_VOLUME_DOWN
                || keyCode == KeyEvent.KEYCODE_VOLUME_MUTE) {
            return false;
        }""",
    )
    source = exact(
        source,
        "        QuadNative.surfaceOnSurfaceChanged(surface, width, height);",
        """        QuadNative.surfaceOnSurfaceChanged(surface, width, height);
        java.io.File files = getContext().getFilesDir();
        if (new java.io.File(files, "noema-native-smoke-enabled").isFile()) {
            int[] location = new int[2];
            getLocationOnScreen(location);
            try (java.io.FileWriter out = new java.io.FileWriter(
                    new java.io.File(files, "noema-native-smoke-origin"))) {
                out.write(location[0] + " " + location[1]);
            } catch (java.io.IOException ignored) {}
        }""",
    )
    source = exact(
        source, "    public QuadSurface(Context context){",
        """    private boolean noemaInputActive;
    private final android.text.Editable noemaComposing = new android.text.SpannableStringBuilder();

    public void setNoemaInputActive(boolean active) {
        noemaInputActive = active;
        noemaComposing.clear();
        android.view.inputmethod.BaseInputConnection.removeComposingSpans(noemaComposing);
    }

    @Override
    public boolean onCheckIsTextEditor() {
        return noemaInputActive;
    }

    public QuadSurface(Context context){""",
    )
    source = exact(
        source,
        """        InputConnection connection = super.onCreateInputConnection(outAttrs);
        outAttrs.imeOptions |= EditorInfo.IME_FLAG_NO_FULLSCREEN;
        return connection;""",
        """        if (!noemaInputActive) return super.onCreateInputConnection(outAttrs);
        outAttrs.inputType = android.text.InputType.TYPE_CLASS_TEXT;
        outAttrs.imeOptions |= EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_ACTION_DONE;
        return new android.view.inputmethod.BaseInputConnection(this, true) {
            @Override
            public android.text.Editable getEditable() {
                return noemaComposing;
            }

            @Override
            public boolean commitText(CharSequence text, int position) {
                if (!noemaInputActive) return false;
                super.commitText(text, position);
                for (int index = 0, emitted = 0; index < text.length() && emitted < 256; emitted++) {
                    int scalar = Character.codePointAt(text, index);
                    index += Character.charCount(scalar);
                    if (!Character.isISOControl(scalar) && !(scalar >= 0xd800 && scalar <= 0xdfff)) {
                        QuadNative.surfaceOnCharacter(scalar);
                    }
                }
                return true;
            }

            @Override
            public boolean deleteSurroundingText(int before, int after) {
                if (!noemaInputActive) return false;
                boolean composing = getComposingSpanStart(noemaComposing) >= 0;
                super.deleteSurroundingText(before, after);
                if (!composing && before > 0) {
                    QuadNative.surfaceOnKeyDown(KeyEvent.KEYCODE_DEL);
                    QuadNative.surfaceOnKeyUp(KeyEvent.KEYCODE_DEL);
                }
                return true;
            }

            @Override
            public boolean performEditorAction(int actionCode) {
                if (!noemaInputActive) return false;
                QuadNative.surfaceOnKeyDown(KeyEvent.KEYCODE_ENTER);
                QuadNative.surfaceOnKeyUp(KeyEvent.KEYCODE_ENTER);
                return true;
            }
        };""",
    )
    source = exact(
        source, "                        imm.showSoftInput(view, 0);",
        """                        view.setNoemaInputActive(true);
                        view.requestFocus();
                        imm.restartInput(view);
                        imm.showSoftInput(view, 0);""",
    )
    source = exact(
        source, "                        imm.hideSoftInputFromWindow(view.getWindowToken(),0);",
        """                        view.setNoemaInputActive(false);
                        imm.hideSoftInputFromWindow(view.getWindowToken(),0);
                        imm.restartInput(view);""",
    )
    source = exact(
        source, "    private QuadSurface view;",
        """    private native boolean configureNative(String files);
    private native void setNativeForeground(boolean foreground);
    private boolean noemaReady;
    private AudioFocusBridge noemaAudio;
    private QuadSurface view;""",
    )
    source = exact(
        source, "        this.requestWindowFeature(Window.FEATURE_NO_TITLE);",
        """        this.requestWindowFeature(Window.FEATURE_NO_TITLE);
        setVolumeControlStream(android.media.AudioManager.STREAM_MUSIC);
        java.io.File files = getFilesDir();
        noemaReady = files != null && configureNative(files.getAbsolutePath());
        if (!noemaReady) {
            android.widget.TextView error = new android.widget.TextView(this);
            error.setText("NOEMA could not start: app-private storage is unavailable.");
            error.setPadding(24, 24, 24, 24);
            setContentView(error);
            return;
        }
        noemaAudio = new AudioFocusBridge(this);""",
    )
    for phase in ("OnResume", "OnPause", "OnDestroy"):
        callback = f"QuadNative.activity{phase}();"
        source = exact(source, callback, "if (noemaReady) " + callback)
    source = exact(
        source, "if (noemaReady) QuadNative.activityOnResume();",
        """if (noemaReady) {
            setNativeForeground(true);
            noemaAudio.resume();
            QuadNative.activityOnResume();
        }""",
    )
    source = exact(
        source, "        super.onPause();",
        """        if (noemaReady) {
            setNativeForeground(false);
            noemaAudio.pause();
        }
        super.onPause();""",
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
    source = exact(
        source, "    public void onBackPressed() {",
        """    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus && noemaAudio != null) noemaAudio.windowFocusGained();
    }

    @Override
    public void onBackPressed() {""",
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
