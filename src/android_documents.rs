//! User-selected Android storage documents; never enumerate external storage.
use jni::{
    objects::{JByteArray, JObject, JValue},
    sys::{jint, jlong},
    JNIEnv,
};
use noema_core::SpecimenBundle;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex,
};

const MAX_BYTES: usize = 256 * 1024;
const ACTIVITY: &str = "com.shamelesabyss.noema.android.DocumentActivity";
static NEXT_REQUEST: AtomicU64 = AtomicU64::new(1);
static ACTIVE_REQUEST: AtomicU64 = AtomicU64::new(0);
static RESULT: Mutex<Option<(u64, Reply)>> = Mutex::new(None);

pub(crate) enum Reply {
    Cancelled,
    Imported(Result<SpecimenBundle, String>),
    Exported,
    ExportFailed,
}

fn open(
    request: u64,
    operation: &str,
    filename: &str,
    bytes: Option<&[u8]>,
) -> jni::errors::Result<()> {
    let (vm, app) = crate::android_host::app_context();
    let mut env = vm.attach_current_thread()?;
    let activity = JObject::from(env.new_string(ACTIVITY)?);
    let operation = JObject::from(env.new_string(operation)?);
    let filename = JObject::from(env.new_string(filename)?);
    let key_operation = JObject::from(env.new_string("operation")?);
    let key_request = JObject::from(env.new_string("request")?);
    let key_file = JObject::from(env.new_string("filename")?);
    let intent = env.new_object("android/content/Intent", "()V", &[])?;
    env.call_method(
        &intent,
        "setClassName",
        "(Landroid/content/Context;Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(app.as_obj()), JValue::Object(&activity)],
    )?;
    env.call_method(
        &intent,
        "putExtra",
        "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(&key_operation), JValue::Object(&operation)],
    )?;
    env.call_method(
        &intent,
        "putExtra",
        "(Ljava/lang/String;J)Landroid/content/Intent;",
        &[JValue::Object(&key_request), JValue::Long(request as i64)],
    )?;
    env.call_method(
        &intent,
        "putExtra",
        "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(&key_file), JValue::Object(&filename)],
    )?;
    if let Some(bytes) = bytes {
        let contents = JObject::from(env.byte_array_from_slice(bytes)?);
        let key = JObject::from(env.new_string("payload")?);
        env.call_method(
            &intent,
            "putExtra",
            "(Ljava/lang/String;[B)Landroid/content/Intent;",
            &[JValue::Object(&key), JValue::Object(&contents)],
        )?;
    }
    env.call_method(
        &intent,
        "addFlags",
        "(I)Landroid/content/Intent;",
        &[JValue::Int(0x1000_0000)],
    )?;
    let launched = env.call_method(
        app.as_obj(),
        "startActivity",
        "(Landroid/content/Intent;)V",
        &[JValue::Object(&intent)],
    );
    if env.exception_check()? {
        env.exception_clear()?;
    }
    launched?;
    Ok(())
}

fn request(operation: &str, filename: &str, bytes: Option<&[u8]>) -> Result<u64, String> {
    if bytes.is_some_and(|data| data.is_empty() || data.len() > MAX_BYTES) {
        return Err("The export exceeds the Android document size limit.".into());
    }
    let request = NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);
    if ACTIVE_REQUEST
        .compare_exchange(0, request, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("Finish the current document picker first.".into());
    }
    if open(request, operation, filename, bytes).is_err() {
        ACTIVE_REQUEST.store(0, Ordering::Release);
        return Err("Android document picker unavailable.".into());
    }
    Ok(request)
}

pub(crate) fn import() -> Result<u64, String> {
    request("import", "", None)
}

pub(crate) fn export(bundle: &SpecimenBundle) -> Result<u64, String> {
    let name = format!(
        "{}.noema.json",
        noema_core::format_hex_seed(bundle.genome.seed)
    );
    let text = bundle.to_json_pretty()?;
    request("export", &name, Some(text.as_bytes()))
}

pub(crate) fn export_observation(text: &str) -> Result<u64, String> {
    request(
        "export",
        "NOEMA-Wilds-observation.json",
        Some(text.as_bytes()),
    )
}

pub(crate) fn take(request: u64) -> Option<Reply> {
    let mut result = RESULT.lock().ok()?;
    if result.as_ref().is_some_and(|(id, _)| *id == request) {
        let reply = result.take().map(|(_, reply)| reply);
        ACTIVE_REQUEST.store(0, Ordering::Release);
        reply
    } else {
        None
    }
}

pub(crate) fn abandon(request: u64) {
    if ACTIVE_REQUEST
        .compare_exchange(request, 0, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        if let Ok(mut result) = RESULT.lock() {
            if result.as_ref().is_some_and(|(id, _)| *id == request) {
                result.take();
            }
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_shamelesabyss_noema_android_DocumentActivity_complete(
    env: JNIEnv<'_>,
    _class: JObject<'_>,
    request: jlong,
    status: jint,
    bytes: JByteArray<'_>,
) {
    let request = request as u64;
    if ACTIVE_REQUEST.load(Ordering::Acquire) != request || request == 0 {
        return;
    }
    let reply = match status {
        0 => Reply::Cancelled,
        1 => Reply::Imported(
            if bytes.is_null()
                || !matches!(env.get_array_length(&bytes), Ok(v) if v > 0 && v as usize <= MAX_BYTES)
            {
                Err("Selected DNA file is invalid or too large.".into())
            } else {
                env.convert_byte_array(&bytes)
                    .map_err(|_| "Could not read the selected DNA bytes.".to_string())
                    .and_then(|data| {
                        String::from_utf8(data).map_err(|_| "DNA file must be UTF-8.".into())
                    })
                    .and_then(|text| SpecimenBundle::from_json_str(&text))
            },
        ),
        2 => Reply::Exported,
        4 => Reply::ExportFailed,
        _ => Reply::Imported(Err("Could not read the selected DNA document.".into())),
    };
    if let Ok(mut result) = RESULT.lock() {
        if ACTIVE_REQUEST.load(Ordering::Acquire) == request && result.is_none() {
            *result = Some((request, reply));
        }
    }
}
