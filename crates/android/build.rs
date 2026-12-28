fn main() {
    // Tauri only builds the phone app.
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "android") {
        tauri_build::build();
    }
}
