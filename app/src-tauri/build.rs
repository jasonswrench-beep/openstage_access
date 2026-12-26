// SPDX-License-Identifier: Apache-2.0
fn main() {
    // Naming the commands makes each one need a permission, which only the main window's capability gives.
    let commands = tauri_build::AppManifest::new().commands(&["access", "choose_files", "choose_folder", "save_report", "save_in", "open_file", "show_file"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands)).expect("the program's build settings are wrong");
}
