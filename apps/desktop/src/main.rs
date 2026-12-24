//! The desktop shell: the same page as the browser version, with native save dialogs, printing
//! and files opened from Finder or Explorer.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(unix)]
mod live;
mod keys;

use base64::{engine::general_purpose::STANDARD, Engine};
use std::{fs, path::PathBuf, sync::Mutex};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    AppHandle, Emitter, Manager, State, WebviewWindow,
};
use tauri_plugin_dialog::DialogExt;

/// Files the person picked in a save dialog or opened from the system. The page only ever holds
/// a number into this list, so it cannot write anywhere else.
#[derive(Default)]
struct Files {
    places: Mutex<Vec<PathBuf>>,
    /// Projects opened from outside that the page has not shown yet.
    waiting: Mutex<Vec<PathBuf>>,
}

#[derive(serde::Serialize)]
struct Place {
    id: usize,
    name: String,
}

impl Files {
    fn remember(&self, path: PathBuf) -> Result<Place, String> {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let mut places = self.places.lock().map_err(|e| e.to_string())?;
        places.push(path);
        Ok(Place { id: places.len() - 1, name })
    }

    /// Writes beside the file first, so a full disk cannot destroy the previous version.
    fn write(&self, id: usize, body: &[u8]) -> Result<(), String> {
        let path = self.places.lock().map_err(|e| e.to_string())?.get(id).cloned().ok_or("no place to save was chosen")?;
        let part = path.with_file_name(format!("{}.part", path.file_name().unwrap_or_default().to_string_lossy()));
        fs::write(&part, body).and_then(|_| fs::rename(&part, &path)).map_err(|e| {
            let _ = fs::remove_file(&part);
            format!("{}: {e}", path.display())
        })
    }
}

/// Asks where to save. Nothing comes back when the person cancels.
#[tauri::command]
async fn choose_place(app: AppHandle, files: State<'_, Files>, name: String) -> Result<Option<Place>, String> {
    let picked = app.dialog().file().set_file_name(name).blocking_save_file();
    picked.map(|p| files.remember(p.into_path().map_err(|e| e.to_string())?)).transpose()
}

#[tauri::command]
fn save_text(files: State<Files>, id: usize, body: String) -> Result<(), String> {
    files.write(id, body.as_bytes())
}

/// Pictures come over as base64, because messages from the page are text.
#[tauri::command]
fn save_bytes(files: State<Files>, id: usize, data: String) -> Result<(), String> {
    files.write(id, &STANDARD.decode(data).map_err(|e| e.to_string())?)
}

#[tauri::command]
fn print_page(window: WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return window.with_webview(|view| print_on_mac(&view)).map_err(|e| e.to_string());
    #[cfg(not(target_os = "macos"))]
    window.print().map_err(|e| e.to_string())
}

/// The toolkit prints to the very edge of the paper on a Mac, so the print job is set up here.
#[cfg(target_os = "macos")]
fn print_on_mac(view: &tauri::webview::PlatformWebview) {
    const MARGIN: f64 = 42.0; // points, about 15 mm
    // Safety: Tauri calls this on the main thread and keeps the web view alive for the call.
    unsafe {
        let Some(view) = view.inner().cast::<objc2_web_kit::WKWebView>().as_ref() else { return };
        let Some(window) = view.window() else { return };
        let info = objc2_app_kit::NSPrintInfo::sharedPrintInfo();
        info.setTopMargin(MARGIN);
        info.setBottomMargin(MARGIN);
        info.setLeftMargin(MARGIN);
        info.setRightMargin(MARGIN);
        let job = view.printOperationWithPrintInfo(&info);
        job.setCanSpawnSeparateThread(true);
        job.runOperationModalForWindow_delegate_didRunSelector_contextInfo(&window, None, None, std::ptr::null_mut());
    }
}

/// Projects waiting to be shown: where each one lives, and its text.
#[tauri::command]
fn waiting_projects(files: State<Files>) -> Result<Vec<(Place, String)>, String> {
    let paths = std::mem::take(&mut *files.waiting.lock().map_err(|e| e.to_string())?);
    paths
        .into_iter()
        .map(|p| {
            let text = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            Ok((files.remember(p)?, text))
        })
        .collect()
}

/// The door for agents, and the questions the page has not answered yet.
#[cfg(unix)]
#[derive(Default)]
struct Agents {
    door: Mutex<Option<live::Live>>,
    open: Mutex<std::collections::HashMap<u64, std::sync::mpsc::Sender<Result<serde_json::Value, String>>>>,
}

/// Lets agents in or shuts them out. Only the page calls this, when the person says so.
#[cfg(unix)]
#[tauri::command]
fn let_agents_in(app: AppHandle, agents: State<Agents>, on: bool) -> Result<(), String> {
    let mut door = agents.door.lock().map_err(|e| e.to_string())?;
    // Shut the old one first, so two can never be open.
    *door = None;
    if !on {
        return Ok(());
    }
    let next = std::sync::atomic::AtomicU64::new(1);
    let ask = move |mut q: serde_json::Value| {
        let (id, agents) = (next.fetch_add(1, std::sync::atomic::Ordering::Relaxed), app.state::<Agents>());
        let (tell, told) = std::sync::mpsc::channel();
        agents.open.lock().map_err(|e| e.to_string())?.insert(id, tell);
        q["id"] = id.into();
        let answer = app.emit("agent-ask", q).map_err(|e| e.to_string()).and_then(|_| {
            told.recv_timeout(std::time::Duration::from_secs(10)).map_err(|_| "the window did not answer in time. It may be busy or showing a dialog".to_string())
        });
        if let Ok(mut open) = agents.open.lock() {
            open.remove(&id);
        }
        answer?
    };
    let folder = live::folder().ok_or("there is no home folder to put the socket in")?;
    *door = Some(live::Live::open(&folder, std::sync::Arc::new(ask)).map_err(|e| format!("agents could not be let in: {e}"))?);
    Ok(())
}
#[cfg(not(unix))]
#[tauri::command]
fn let_agents_in(on: bool) -> Result<(), String> {
    if on { Err("agents can see a window only on a Mac so far".into()) } else { Ok(()) }
}

/// The page's answer to one question.
#[tauri::command]
fn agent_reply(app: AppHandle, id: u64, ok: Option<serde_json::Value>, error: Option<String>) {
    #[cfg(unix)]
    if let Some(tell) = app.state::<Agents>().open.lock().ok().and_then(|mut o| o.remove(&id)) {
        let _ = tell.send(error.map_or_else(|| Ok(ok.unwrap_or_default()), Err));
    }
    #[cfg(not(unix))]
    let _ = (app, id, ok, error);
}

/// The usual menus, with this app's own commands added to File. The page carries them out.
fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::default(app)?;
    let items = [
        ("open", "Open…", "CmdOrCtrl+O"),
        ("save", "Save", "CmdOrCtrl+S"),
        ("save-as", "Save As…", "CmdOrCtrl+Shift+S"),
        ("report", "Print Report…", "CmdOrCtrl+P"),
    ];
    let file = menu.items()?.into_iter().find_map(|i| i.as_submenu().filter(|s| s.text().is_ok_and(|t| t == "File")).cloned());
    if let Some(file) = file {
        for (at, (id, text, keys)) in items.into_iter().enumerate() {
            file.insert(&MenuItem::with_id(app, id, text, true, Some(keys))?, at)?;
        }
        file.insert(&PredefinedMenuItem::separator(app)?, items.len())?;
        #[cfg(unix)]
        {
            file.insert(&MenuItem::with_id(app, "agents", "Let Agents See This Window…", true, None::<&str>)?, items.len() + 1)?;
            file.insert(&PredefinedMenuItem::separator(app)?, items.len() + 2)?;
        }
    }
    // The system's own Quit ends the app at once, unsaved work and all. Ours closes the window,
    // and the page asks first.
    #[cfg(target_os = "macos")]
    if let Some(first) = menu.items()?.first().and_then(|i| i.as_submenu()) {
        if let Some(last) = first.items()?.len().checked_sub(1) {
            first.remove_at(last)?;
            first.append(&MenuItem::with_id(app, "quit", "Quit Isocratic", true, Some("Cmd+Q"))?)?;
        }
    }
    Ok(menu)
}

fn main() {
    let first: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter(|p| p.is_file()).collect();
    let builder = tauri::Builder::default();
    #[cfg(unix)]
    let builder = builder.manage(Agents::default());
    builder
        .plugin(tauri_plugin_dialog::init())
        .menu(menu)
        .on_menu_event(|app, event| {
            if event.id().as_ref() == "quit" {
                for window in app.webview_windows().into_values() {
                    let _ = window.close();
                }
                return;
            }
            let _ = app.emit("menu", event.id().as_ref());
        })
        .manage(Files { waiting: Mutex::new(first), ..Files::default() })
        .invoke_handler(tauri::generate_handler![choose_place, save_text, save_bytes, print_page, waiting_projects, let_agents_in, agent_reply, keys::remember_key, keys::remembered_key, keys::forget_key])
        .build(tauri::generate_context!())
        .expect("Isocratic could not start")
        .run(|_app, _event| {
            // The socket goes when the app goes.
            #[cfg(unix)]
            if let tauri::RunEvent::Exit = _event {
                if let Ok(mut door) = _app.state::<Agents>().door.lock() {
                    *door = None;
                }
            }
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            if let tauri::RunEvent::Opened { urls } = _event {
                if let Ok(mut w) = _app.state::<Files>().waiting.lock() {
                    w.extend(urls.iter().filter_map(|u| u.to_file_path().ok()));
                }
                let _ = _app.emit("projects-waiting", ());
            }
        });
}
