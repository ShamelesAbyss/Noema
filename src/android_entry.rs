#![cfg(target_os = "android")]

include!("main.rs");

mod android_documents;
mod android_host;
mod android_hub;

#[no_mangle]
pub extern "C" fn quad_main() {
    // MainActivity initializes this before forwarding lifecycle callbacks.
    let Some(files) = android_host::try_files_root() else {
        return;
    };
    macroquad::Window::from_config(window_conf(), android_hub::run(files.to_path_buf()));
}
