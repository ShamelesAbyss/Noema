#![cfg(target_os = "android")]

include!("main.rs");

mod android_documents;
mod android_host;
mod android_hub;
mod android_world_library;

#[no_mangle]
pub extern "C" fn quad_main() {
    // MainActivity initializes this before forwarding lifecycle callbacks.
    let Some(files) = android_host::try_files_root() else {
        return;
    };
    let mut config = window_conf();
    // Android GLES drivers are not required to expose a multisampled window
    // config. Keep the desktop request, but let the Android chooser use a
    // non-MSAA config (including software-rendered test devices).
    config.sample_count = 0;
    macroquad::Window::from_config(config, android_hub::run(files.to_path_buf()));
}
