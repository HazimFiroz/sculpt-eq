// Sculpt EQ: a parametric EQ front end for Equalizer APO.
// The interface (crates/ui) runs in WebView2 as WebAssembly, with the DSP of the `sculpt-dsp` crate.
// This process owns everything else: Equalizer APO's files, file dialogs, downloads, storage and the tray.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apo;
mod migrate;
mod store;
mod updater;

use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent, Wry};
use tauri_plugin_dialog::DialogExt;

struct Tray {
    bypass: CheckMenuItem<Wry>,
    mute: CheckMenuItem<Wry>,
}
struct Ctx {
    store: store::Store,
    /// Equalizer APO config folder used until the user chooses one.
    default_apo_dir: PathBuf,
    /// Equalizer APO config folder chosen by the user (None = the default).
    apo_dir: Mutex<Option<PathBuf>>,
    tray: Mutex<Option<Tray>>,
    /// Closing the window hides it to the tray (the default) instead of quitting.
    close_to_tray: AtomicBool,
}
impl Ctx {
    fn apo_dir(&self) -> PathBuf {
        self.apo_dir.lock().unwrap().clone().unwrap_or_else(|| self.default_apo_dir.clone())
    }
    fn settings_path(&self) -> PathBuf {
        self.store.dir().join("settings.json")
    }
}

// ---------------- Equalizer APO ----------------
#[tauri::command]
fn apo_status(ctx: State<Ctx>) -> apo::Status {
    apo::status(&ctx.apo_dir())
}
#[tauri::command]
fn apo_write(ctx: State<Ctx>, text: String) -> apo::Outcome {
    apo::write(&ctx.apo_dir(), &text)
}
#[tauri::command]
fn apo_connect(ctx: State<Ctx>) -> apo::Outcome {
    apo::connect(&ctx.apo_dir())
}
#[tauri::command]
fn apo_disconnect(ctx: State<Ctx>) -> apo::Outcome {
    apo::disconnect(&ctx.apo_dir())
}
#[tauri::command]
async fn apo_choose_dir(app: AppHandle) -> apo::Status {
    let picked = app.dialog().file().set_title("Select the Equalizer APO config folder").blocking_pick_folder();
    let ctx = app.state::<Ctx>();
    if let Some(p) = picked.and_then(|p| p.into_path().ok()) {
        let _ = store::write_atomic(&ctx.settings_path(), json!({ "configDir": p }).to_string().as_bytes());
        *ctx.apo_dir.lock().unwrap() = Some(p);
    }
    apo::status(&ctx.apo_dir())
}

// ---------------- files ----------------
#[derive(Serialize)]
struct TextFile {
    name: String,
    text: String,
}
#[tauri::command]
async fn file_open(app: AppHandle, title: String) -> Result<Option<TextFile>, String> {
    let Some(p) = app
        .dialog()
        .file()
        .set_title(&title)
        .add_filter("Text / CSV", &["txt", "csv", "tsv"])
        .add_filter("All files", &["*"])
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())
    else {
        return Ok(None);
    };
    let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
    if bytes.len() > 20 * 1024 * 1024 {
        return Err("That file is too large to be a measurement or filter list".into());
    }
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(Some(TextFile { name, text: String::from_utf8_lossy(&bytes).into_owned() }))
}
#[tauri::command]
async fn file_save(app: AppHandle, name: String, text: String) -> Result<bool, String> {
    let Some(p) = app.dialog().file().set_file_name(&name).add_filter("Text", &["txt"]).blocking_save_file().and_then(|p| p.into_path().ok()) else {
        return Ok(false);
    };
    std::fs::write(p, text).map_err(|e| e.to_string())?;
    Ok(true)
}

// ---------------- impulse responses (parsed and analysed natively) ----------------
#[derive(Serialize)]
struct Ir {
    path: String,
    name: String,
    info: String,
    resp: Vec<f64>,
}
fn analyse_ir(path: PathBuf) -> Result<Ir, String> {
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let w = sculpt_dsp::wav::parse_wav(&bytes)?;
    let resp = sculpt_dsp::wav::ir_response(&w.channels[0], w.rate);
    Ok(Ir {
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        path: path.display().to_string(),
        info: w.describe(),
        resp,
    })
}
#[tauri::command]
async fn ir_load(app: AppHandle) -> Result<Option<Ir>, String> {
    let Some(p) = app.dialog().file().set_title("Load impulse response (WAV)").add_filter("WAV", &["wav"]).blocking_pick_file().and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || analyse_ir(p)).await.map_err(|e| e.to_string())?.map(Some)
}
/// Re-analyse the impulse response saved in the session (so its curve is back after a restart).
#[tauri::command]
async fn ir_reload(path: String) -> Result<Ir, String> {
    tauri::async_runtime::spawn_blocking(move || analyse_ir(PathBuf::from(path))).await.map_err(|e| e.to_string())?
}

// ---------------- network (squig.link) ----------------
#[tauri::command]
async fn fetch_text(url: String) -> Value {
    let res: Result<String, String> = async {
        let u = reqwest::Url::parse(&url).map_err(|e| e.to_string())?;
        if u.scheme() != "https" {
            return Err("Only https:// addresses are allowed".into());
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("SculptEQ/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| e.to_string())?;
        let r = client.get(u).send().await.map_err(|e| e.to_string())?;
        if !r.status().is_success() {
            return Err(format!("HTTP {}", r.status().as_u16()));
        }
        if r.content_length().is_some_and(|n| n > 20 * 1024 * 1024) {
            return Err("Response too large".into());
        }
        let b = r.bytes().await.map_err(|e| e.to_string())?;
        if b.len() > 20 * 1024 * 1024 {
            return Err("Response too large".into());
        }
        Ok(String::from_utf8_lossy(&b).into_owned())
    }
    .await;
    match res {
        Ok(text) => json!({ "ok": true, "text": text }),
        Err(e) => json!({ "ok": false, "error": e }),
    }
}

// ---------------- storage ----------------
#[tauri::command]
fn store_set(ctx: State<Ctx>, key: String, value: Value) -> Result<(), String> {
    ctx.store.set(&key, &value)
}
#[tauri::command]
fn store_clear(ctx: State<Ctx>) -> Result<(), String> {
    ctx.store.clear()
}

// ---------------- system ----------------
#[tauri::command]
fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}
/// The Windows accent colour as #rrggbb (Settings > Personalization > Colors).
fn accent() -> String {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        if let Ok(v) = winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Microsoft\\Windows\\DWM").and_then(|k| k.get_value::<u32, _>("AccentColor")) {
            // stored as 0xAABBGGRR
            return format!("#{:02x}{:02x}{:02x}", v & 0xff, (v >> 8) & 0xff, (v >> 16) & 0xff);
        }
    }
    "#0078d4".into()
}
#[tauri::command]
fn sys_accent() -> String {
    accent()
}
#[tauri::command]
fn set_close_to_tray(ctx: State<Ctx>, on: bool) {
    ctx.close_to_tray.store(on, Ordering::Relaxed);
}
#[tauri::command]
fn tray_state(ctx: State<Ctx>, bypass: bool, mute: bool) {
    if let Some(t) = ctx.tray.lock().unwrap().as_ref() {
        let _ = t.bypass.set_checked(bypass);
        let _ = t.mute.set_checked(mute);
    }
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Let the page save the session, then exit. (Equalizer APO keeps applying the EQ after Sculpt EQ quits.)
fn quit_app(app: &AppHandle) {
    let _ = app.emit("before-quit", ());
    let h = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        h.exit(0);
    });
}

fn build_tray(app: &AppHandle) -> tauri::Result<Tray> {
    let show = MenuItem::with_id(app, "show", "Show Sculpt EQ", true, None::<&str>)?;
    let bypass = CheckMenuItem::with_id(app, "bypass", "Bypass", true, false, None::<&str>)?;
    let mute = CheckMenuItem::with_id(app, "mute", "Mute", true, false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &PredefinedMenuItem::separator(app)?, &bypass, &mute, &PredefinedMenuItem::separator(app)?, &quit])?;
    let icon = tauri::image::Image::from_bytes(include_bytes!("../../ui/tray.png"))?;
    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("Sculpt EQ")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "show" => show_main(app),
            "quit" => quit_app(app),
            id @ ("bypass" | "mute") => {
                let _ = app.emit("tray-cmd", id);
            }
            _ => {}
        })
        .on_tray_icon_event(|t, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_main(t.app_handle());
            }
        })
        .build(app)?;
    Ok(Tray { bypass, mute })
}

/// The app people install. Development builds under another identifier must not touch the EQ that is playing.
const SHIPPING_ID: &str = "com.sculpt.eq";

/// Equalizer APO's own folder for the shipping app, a scratch folder inside `data` for any other identifier.
fn default_apo_dir(identifier: &str, data: &Path) -> PathBuf {
    if identifier == SHIPPING_ID {
        return apo::default_dir();
    }
    let dir = data.join("apo-scratch");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Import 0.2.x presets and session the first time this version runs. The Equalizer APO folder is only imported by
/// the shipping app (see `default_apo_dir`).
fn migrate_once(ctx: &Ctx, shipping: bool) {
    let marker = ctx.store.dir().join("imported-from-0.2.txt");
    if marker.exists() || !ctx.store.is_empty() {
        return;
    }
    let Some(roaming) = std::env::var_os("APPDATA").map(PathBuf::from) else { return };
    let old = roaming.join("sculpt-eq");
    let mut found = Vec::new();
    for (k, v) in migrate::from_electron(&old) {
        if ctx.store.set(&k, &v).is_ok() {
            found.push(k);
        }
    }
    if let Some(d) = migrate::electron_config_dir(&old).filter(|_| shipping) {
        let _ = store::write_atomic(&ctx.settings_path(), json!({ "configDir": d }).to_string().as_bytes());
        found.push("configDir".into());
    }
    let _ = std::fs::create_dir_all(ctx.store.dir());
    let _ = std::fs::write(&marker, format!("Looked in {} and imported: {}\n", old.display(), if found.is_empty() { "nothing".into() } else { found.join(", ") }));
}

fn main() {
    tauri::Builder::default()
        // must come first: a second launch just brings the running window forward
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updater::Pending::default())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let id = &app.config().identifier;
            let ctx = Ctx { default_apo_dir: default_apo_dir(id, &dir), store: store::Store::new(dir), apo_dir: Mutex::new(None), tray: Mutex::new(None), close_to_tray: AtomicBool::new(true) };
            migrate_once(&ctx, id == SHIPPING_ID);
            if let Some(d) = std::fs::read_to_string(ctx.settings_path()).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| v["configDir"].as_str().map(PathBuf::from)) {
                *ctx.apo_dir.lock().unwrap() = Some(d);
            }
            // the page gets its stored data before any of its scripts run, so start-up stays synchronous
            let init = format!("window.__SCULPT_STORE__ = {};", Value::Object(ctx.store.load_all()));
            app.manage(ctx);
            let win = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Sculpt EQ")
                .inner_size(1400.0, 880.0)
                .min_inner_size(1050.0, 700.0)
                .decorations(false)
                .background_color(tauri::window::Color(14, 14, 16, 255))
                .initialization_script(&init)
                // let the page receive dropped files itself (it reads their text with the File API)
                .disable_drag_drop_handler()
                .build()?;
            // closing the window (✕, Alt+F4, the taskbar) hides it to the tray, like Peace; Quit is in the tray menu
            let h = app.handle().clone();
            win.on_window_event(move |e| {
                if let WindowEvent::CloseRequested { api, .. } = e {
                    let ctx = h.state::<Ctx>();
                    if ctx.close_to_tray.load(Ordering::Relaxed) && ctx.tray.lock().unwrap().is_some() {
                        api.prevent_close();
                        if let Some(w) = h.get_webview_window("main") {
                            let _ = w.hide();
                        }
                    }
                }
            });
            match build_tray(app.handle()) {
                Ok(t) => *app.state::<Ctx>().tray.lock().unwrap() = Some(t),
                Err(e) => eprintln!("tray unavailable: {e}"),
            }
            // tell the page when the Windows accent colour changes
            let h = app.handle().clone();
            std::thread::spawn(move || {
                let mut last = accent();
                loop {
                    std::thread::sleep(Duration::from_secs(3));
                    let now = accent();
                    if now != last {
                        let _ = h.emit("accent", &now);
                        last = now;
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            apo_status,
            apo_write,
            apo_connect,
            apo_disconnect,
            apo_choose_dir,
            file_open,
            file_save,
            ir_load,
            ir_reload,
            fetch_text,
            store_set,
            store_clear,
            app_version,
            sys_accent,
            set_close_to_tray,
            tray_state,
            updater::update_check,
            updater::update_install
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sculpt EQ");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_shipping_app_defaults_to_the_real_equalizer_apo_folder() {
        let shipped: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let dev: Value = serde_json::from_str(include_str!("../tauri.test.conf.json")).unwrap();
        let d = tempfile::tempdir().unwrap();
        assert_eq!(default_apo_dir(shipped["identifier"].as_str().unwrap(), d.path()), apo::default_dir());
        let scratch = default_apo_dir(dev["identifier"].as_str().unwrap(), d.path());
        assert_eq!(scratch, d.path().join("apo-scratch"));
        assert!(scratch.is_dir());
    }
}
