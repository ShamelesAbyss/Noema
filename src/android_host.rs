use jni::{
    objects::{GlobalRef, JClass, JObject, JString, JValue},
    sys::{jboolean, JNI_FALSE, JNI_TRUE},
    JNIEnv, JavaVM,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
};

struct AndroidHost {
    files: PathBuf,
    application: GlobalRef,
    vm: JavaVM,
}

static HOST: OnceLock<AndroidHost> = OnceLock::new();
static FOREGROUND: AtomicBool = AtomicBool::new(false);

static AUDIO_FOCUS: AtomicBool = AtomicBool::new(false);
static AUDIO_WANTED: AtomicBool = AtomicBool::new(false);

pub(crate) fn audio_allowed() -> bool {
    foreground() && AUDIO_FOCUS.load(Ordering::Acquire)
}

#[no_mangle]
pub extern "system" fn Java_com_shamelesabyss_noema_android_AudioFocusBridge_setNativeAudioFocus(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    allowed: jboolean,
) {
    AUDIO_FOCUS.store(allowed == JNI_TRUE, Ordering::Release);
}

/// Publish desired playback only on change. Java schedules the platform focus
/// call on the UI thread. No JVM work occurs in the audio callback.
pub(crate) fn set_audio_wanted(wanted: bool, retry: bool) {
    let changed = AUDIO_WANTED.swap(wanted, Ordering::AcqRel) != wanted;
    if !changed && !retry {
        return;
    }
    if !wanted || retry {
        AUDIO_FOCUS.store(false, Ordering::Release);
    }
    let Some(host) = HOST.get() else { return };
    let Ok(mut env) = host.vm.attach_current_thread() else {
        return;
    };
    let call = env.with_local_frame(8, |env| {
        let loader = env
            .call_method(
                host.application.as_obj(),
                "getClassLoader",
                "()Ljava/lang/ClassLoader;",
                &[],
            )?
            .l()?;
        let name: JObject<'_> = env
            .new_string("com.shamelesabyss.noema.android.AudioFocusBridge")?
            .into();
        let class = env
            .call_method(
                loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        env.call_static_method(
            JClass::from(class),
            "setPlaybackWanted",
            "(ZZ)V",
            &[
                JValue::Bool(u8::from(wanted)),
                JValue::Bool(u8::from(retry)),
            ],
        )?;
        Ok::<_, jni::errors::Error>(())
    });
    if let Err(error) = call {
        let _ = env.exception_clear();
        eprintln!("NOEMA Android media focus bridge: {error}");
    }
}

pub(crate) fn foreground() -> bool {
    FOREGROUND.load(Ordering::Acquire)
}

#[no_mangle]
pub extern "system" fn Java_com_shamelesabyss_noema_android_MainActivity_setNativeForeground(
    _env: JNIEnv<'_>,
    _activity: JObject<'_>,
    foreground: jboolean,
) {
    FOREGROUND.store(foreground == JNI_TRUE, Ordering::Release);
}

pub(crate) fn try_files_root() -> Option<&'static Path> {
    HOST.get().map(|host| host.files.as_path())
}

pub(crate) fn files_root() -> &'static Path {
    try_files_root().expect("Android host must configure before launch")
}

pub(crate) fn app_context() -> (&'static JavaVM, &'static GlobalRef) {
    let host = HOST
        .get()
        .expect("Android host must configure before launch");
    (&host.vm, &host.application)
}

#[no_mangle]
pub extern "system" fn Java_com_shamelesabyss_noema_android_MainActivity_configureNative(
    mut env: JNIEnv<'_>,
    activity: JObject<'_>,
    path: JString<'_>,
) -> jboolean {
    let Ok(value) = env.get_string(&path) else {
        return JNI_FALSE;
    };
    let files = PathBuf::from(String::from(value));
    let Ok(files) = files.canonicalize() else {
        return JNI_FALSE;
    };
    if !files.is_absolute() || !files.is_dir() {
        return JNI_FALSE;
    }
    if let Some(host) = HOST.get() {
        return if host.files == files {
            JNI_TRUE
        } else {
            JNI_FALSE
        };
    }
    let Ok(app) = env
        .call_method(
            &activity,
            "getApplicationContext",
            "()Landroid/content/Context;",
            &[],
        )
        .and_then(|v| v.l())
    else {
        return JNI_FALSE;
    };
    if app.is_null() {
        return JNI_FALSE;
    }
    let Ok(application) = env.new_global_ref(app) else {
        return JNI_FALSE;
    };
    let Ok(vm) = env.get_java_vm() else {
        return JNI_FALSE;
    };
    let app_ptr = application.as_obj().as_raw();
    let vm_ptr = vm.get_java_vm_pointer();
    if HOST
        .set(AndroidHost {
            files,
            application,
            vm,
        })
        .is_err()
    {
        return JNI_FALSE;
    }

    // The Activity calls from its UI thread before the Miniquad render thread
    // starts. HOST owns the application GlobalRef for the process lifetime.
    unsafe {
        ndk_context::initialize_android_context(vm_ptr.cast(), app_ptr.cast());
    }
    JNI_TRUE
}

// Only a debuggable emulator setup can plant this app-private request via
// run-as before launch. Never export real profiles or write a normal log.
pub(crate) fn smoke_mark(marker: &str) {
    let root = files_root();
    if root.join("noema-native-smoke-enabled").is_file() {
        let _ = std::fs::write(root.join("noema-native-smoke-receipt"), marker);
    }
}

// Separate receipts leave the existing launch/drag protocol untouched.
pub(crate) fn smoke_journal_mark(marker: &str) {
    let root = files_root();
    if root.join("noema-native-smoke-enabled").is_file() {
        let _ = std::fs::write(root.join("noema-native-smoke-journal"), marker);
    }
}

pub(crate) fn smoke_audio_mark(marker: &str) {
    let root = files_root();
    if root.join("noema-native-smoke-enabled").is_file() {
        let _ = std::fs::write(root.join("noema-native-smoke-audio"), marker);
    }
}

pub(crate) fn smoke_journal_viewport(width: u32, height: u32, has_atlas: bool) {
    let root = files_root();
    if root.join("noema-native-smoke-enabled").is_file() {
        let panel = if has_atlas { "atlas" } else { "census" };
        let _ = std::fs::write(
            root.join("noema-native-smoke-journal-viewport"),
            format!("{width} {height} {panel}"),
        );
    }
}

/// Seed override only for isolated hosted smoke. A private sentinel planted
/// via run-as is required; normal Android hatch behavior stays random.
pub(crate) fn smoke_world_seed() -> Option<u64> {
    let root = files_root();
    if !root.join("noema-native-smoke-enabled").is_file() {
        return None;
    }
    let path = root.join("noema-native-smoke-seed");
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > 21 {
        return None;
    }
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}
