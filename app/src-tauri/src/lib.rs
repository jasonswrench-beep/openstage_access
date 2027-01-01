// SPDX-License-Identifier: Apache-2.0
//! The program's window. The work is in `../../core`; this side opens the computer's file boxes, takes dropped files,
//! and opens a file in its own program.
//!
//! The page never names a path. It asks for a box to be opened, and is told the files' numbers and names; a path is
//! kept on this side. So a page that was somehow taken over could still open only what the person chose.

use openstage_access_core::report::{Format, Made};
use openstage_access_core::session::{call, Shared};
#[cfg(windows)]
use openstage_access_core::word;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_opener::OpenerExt;

type Files<'a> = State<'a, Arc<Shared>>;

/// Runs slow work off the window's own thread, so the window stays alive meanwhile.
async fn apart<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|_| "Something went wrong inside Access with this file. Your file was not changed.".to_string())?
}

fn paths(chosen: Vec<FilePath>) -> Vec<PathBuf> {
    chosen.into_iter().filter_map(|p| p.into_path().ok()).collect()
}

/// The calls that need nothing from the computer but the files already chosen.
#[tauri::command]
async fn access(files: Files<'_>, name: String, args: Value) -> Result<Value, String> {
    let files = files.inner().clone();
    apart(move || call(&files, &name, args)).await
}

/// Asks for files. Nothing (`null`) when the person closed the box.
#[tauri::command]
async fn choose_files(window: WebviewWindow, files: Files<'_>) -> Result<Value, String> {
    let files = files.inner().clone();
    let kinds = ["docx", "doc", "pptx", "html", "htm"];
    let ask = window.dialog().file().set_parent(&window).set_title("Add files to check").add_filter("Word, PowerPoint and HTML files", &kinds);
    apart(move || Ok(ask.blocking_pick_files().map_or(Value::Null, |p| files.add(&paths(p))))).await
}

#[tauri::command]
async fn choose_folder(window: WebviewWindow, files: Files<'_>) -> Result<Value, String> {
    let files = files.inner().clone();
    let ask = window.dialog().file().set_parent(&window).set_title("Choose a folder to check");
    apart(move || Ok(ask.blocking_pick_folder().map_or(Value::Null, |p| files.add(&paths(vec![p]))))).await
}

/// Asks where to save a report and writes it. Gives the file's name, or nothing when the person closed the box.
#[tauri::command]
async fn save_report(window: WebviewWindow, files: Files<'_>, ids: Option<Vec<u64>>, format: Format, made: Made) -> Result<Option<String>, String> {
    let files = files.inner().clone();
    let kind = match format {
        Format::Html => "Web page",
        Format::Pdf => "PDF",
        Format::Csv => "Spreadsheet (CSV)",
        Format::Json => "JSON",
    };
    let name = files.report_name(ids.as_deref(), format);
    let ask = window.dialog().file().set_parent(&window).set_title("Save the report").set_file_name(name).add_filter(kind, &[format.extension()]);
    apart(move || {
        let bytes = files.report(ids.as_deref(), format, &made)?;
        let Some(path) = ask.blocking_save_file().and_then(|p| p.into_path().ok()) else { return Ok(None) };
        if files.is_open(&path) {
            return Err("That is one of the files being checked, so the report was not saved there. Choose another name.".into());
        }
        std::fs::write(&path, bytes).map_err(|e| format!("The report could not be saved: {e}."))?;
        Ok(path.file_name().map(|n| n.to_string_lossy().into_owned()))
    })
    .await
}

/// Saves a repaired copy in a folder the person chooses, for a file whose own folder can't be written to.
#[tauri::command]
async fn save_in(window: WebviewWindow, files: Files<'_>, id: u64) -> Result<Value, String> {
    let files = files.inner().clone();
    let ask = window.dialog().file().set_parent(&window).set_title("Choose a folder for the repaired copy");
    apart(move || {
        let Some(folder) = ask.blocking_pick_folder().and_then(|p| p.into_path().ok()) else { return Ok(Value::Null) };
        serde_json::to_value(files.save(id, Some(&folder))?).map_err(|e| e.to_string())
    })
    .await
}

/// Opens a file, or its repaired copy, in the program the computer uses for it.
#[tauri::command]
fn open_file(app: AppHandle, files: Files<'_>, id: u64, copy: bool) -> Result<(), String> {
    let path = files.path(id, copy)?;
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| format!("It could not be opened: {e}."))
}

/// Shows a file, or its repaired copy, in its folder.
#[tauri::command]
fn show_file(app: AppHandle, files: Files<'_>, id: u64, copy: bool) -> Result<(), String> {
    let path = files.path(id, copy)?;
    app.opener().reveal_item_in_dir(path).map_err(|e| format!("Its folder could not be opened: {e}."))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(mac_menu).on_menu_event(|app, event| {
        if event.id() == "quit" {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.close();
            }
        }
    });
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Arc::new(session()))
        .invoke_handler(tauri::generate_handler![access, choose_files, choose_folder, save_report, save_in, open_file, show_file])
        .on_window_event(|window, event| {
            let WindowEvent::DragDrop(drop) = event else { return };
            match drop {
                DragDropEvent::Enter { .. } => drop_words(window, "drag", json!(true)),
                DragDropEvent::Leave => drop_words(window, "drag", json!(false)),
                DragDropEvent::Drop { paths, .. } => {
                    drop_words(window, "drag", json!(false));
                    let (window, paths) = (window.clone(), paths.clone());
                    let files = window.state::<Arc<Shared>>().inner().clone();
                    // A dropped folder can take a while to read.
                    tauri::async_runtime::spawn_blocking(move || {
                        let added = files.add(&paths);
                        drop_words(&window, "dropped", added);
                    });
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("OpenStage Access could not start")
        .run(|_, event| {
            #[cfg(windows)]
            if let tauri::RunEvent::Exit = event {
                word::finish();
            }
            #[cfg(not(windows))]
            let _ = event;
        });
}

/// Tauri's usual Mac menu, except that Quit closes the window, so it asks about answers that are not saved, as the
/// close button does.
#[cfg(target_os = "macos")]
fn mac_menu(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem};
    let menu = Menu::default(app)?;
    if let Some(own) = menu.items()?.first().and_then(|m| m.as_submenu()) {
        own.remove_at(own.items()?.len() - 1)?;
        own.append(&MenuItem::with_id(app, "quit", "Quit OpenStage Access", true, Some("Cmd+Q"))?)?;
    }
    Ok(menu)
}

/// On Windows, old .doc files are read through the computer's own Word.
fn session() -> Shared {
    #[cfg(windows)]
    return Shared::with_word(Box::new(word::convert));
    #[cfg(not(windows))]
    Shared::default()
}

fn drop_words(window: &tauri::Window, name: &str, what: Value) {
    // A window that is closing has no one left to tell.
    let _ = window.emit(name, what);
}
