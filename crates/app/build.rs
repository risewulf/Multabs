fn main() {
    // Naming the commands makes Tauri check who calls them: see capabilities/.
    let manifest = tauri_build::AppManifest::new().commands(&["command", "site_message"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)).expect("the Tauri configuration is valid");
}
