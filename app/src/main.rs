//! Lafz: hold a key, speak Hindi, English or Hinglish, and finished text appears where you were typing.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hotkey;
mod insert;
mod mic;
mod polish;
mod store;
mod worker;

use lafz_core::format::Script;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use store::{History, Settings, Store};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use worker::Msg;

pub struct App {
    pub store: Store,
    pub settings: Mutex<Settings>,
    pub history: Mutex<History>,
    pub ready: AtomicBool,
    tx: Mutex<Sender<Msg>>,
}

impl App {
    fn send(&self, m: Msg) {
        let _ = self.tx.lock().unwrap().send(m);
    }
}

#[derive(Serialize)]
struct State {
    settings: Settings,
    history: History,
    ready: bool,
    has_key: bool,
    autostart: bool,
    mics: Vec<String>,
    version: &'static str,
}

#[tauri::command(async)]
fn state(app: AppHandle) -> State {
    let a = app.state::<App>();
    let s = State {
        settings: a.settings.lock().unwrap().clone(),
        history: a.history.lock().unwrap().clone(),
        ready: a.ready.load(Ordering::Relaxed),
        has_key: polish::key().is_some(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        mics: mic::list(),
        version: env!("CARGO_PKG_VERSION"),
    };
    s
}

#[tauri::command(async)]
fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    apply(&app, settings)
}

fn apply(app: &AppHandle, s: Settings) -> Result<(), String> {
    let a = app.state::<App>();
    a.store.save_settings(&s).map_err(|e| format!("Your settings could not be saved: {e}"))?;
    let old = std::mem::replace(&mut *a.settings.lock().unwrap(), s.clone());
    if old.hotkey != s.hotkey {
        hotkey::keys().lock().unwrap().set(&s.hotkey);
    }
    if old.script != s.script {
        tick_script(app, s.script);
    }
    let _ = app.emit("settings", &s);
    Ok(())
}

#[tauri::command(async)]
fn set_key(key: String) -> Result<bool, String> {
    polish::save_key(&key)?;
    Ok(polish::key().is_some())
}

/// One small real edit, to show that the key and the model work.
#[tauri::command]
async fn test_key(app: AppHandle) -> Result<String, String> {
    let model = app.state::<App>().settings.lock().unwrap().polish_model.clone();
    let key = polish::key().ok_or("Add your Claude API key first.")?;
    polish::edit(&key, &model, "me and my friend was going to market yesterday", Script::English, Default::default(), &[]).await
}

#[tauri::command(async)]
fn set_autostart(app: AppHandle, on: bool) -> Result<(), String> {
    let a = app.autolaunch();
    if on { a.enable() } else { a.disable() }.map_err(|e| format!("Windows did not change the startup setting: {e}"))
}

#[tauri::command(async)]
fn copy_text(text: String) -> Result<(), String> {
    insert::copy(&text)
}

/// Removes one entry, or all of them.
#[tauri::command(async)]
fn forget(app: AppHandle, id: Option<u64>) -> Result<History, String> {
    let a = app.state::<App>();
    let mut h = a.history.lock().unwrap();
    h.items.retain(|i| id.is_some_and(|id| id != i.id));
    a.store.save_history(&h)?;
    Ok(h.clone())
}

#[tauri::command]
fn talk(app: AppHandle, what: String) {
    let a = app.state::<App>();
    let mut k = hotkey::keys().lock().unwrap();
    match what.as_str() {
        "stop" => {
            k.ended();
            a.send(Msg::Stop)
        }
        "cancel" => {
            k.ended();
            a.send(Msg::Cancel)
        }
        _ => {}
    }
}

#[tauri::command]
fn hide_pill(app: AppHandle) {
    show_pill(&app, false);
}

/// The pill sits above the taskbar of the screen the mouse is on, and never takes the keyboard.
pub fn show_pill(app: &AppHandle, on: bool) {
    let Some(w) = app.get_webview_window("pill") else { return };
    if !on {
        let _ = w.hide();
        return;
    }
    if w.is_visible().unwrap_or(false) {
        return;
    }
    let mon = app.cursor_position().ok().and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten()).or_else(|| app.primary_monitor().ok().flatten());
    if let (Some(m), Ok(size)) = (mon, w.outer_size()) {
        let a = m.work_area();
        let x = a.position.x + (a.size.width as i32 - size.width as i32) / 2;
        let y = a.position.y + a.size.height as i32 - size.height as i32 - (10.0 * m.scale_factor()) as i32;
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
    let _ = w.show();
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

const SCRIPTS: [(&str, &str, Script); 4] = [("auto", "Auto", Script::Auto), ("english", "English", Script::English), ("hinglish", "Hinglish", Script::Hinglish), ("hindi", "हिन्दी", Script::Hindi)];
struct Ticks(Vec<(Script, CheckMenuItem<tauri::Wry>)>);

fn tick_script(app: &AppHandle, s: Script) {
    if let Some(t) = app.try_state::<Ticks>() {
        for (k, i) in &t.0 {
            let _ = i.set_checked(*k == s);
        }
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .invoke_handler(tauri::generate_handler![state, save_settings, set_key, test_key, set_autostart, copy_text, forget, talk, hide_pill])
        .setup(|app| {
            let store = Store::new(&app.path().app_data_dir()?);
            let settings = store.settings();
            let history = store.history();
            let (tx, rx) = std::sync::mpsc::channel();
            hotkey::keys().lock().unwrap().set(&settings.hotkey);
            let script = settings.script;
            app.manage(App { store, settings: Mutex::new(settings), history: Mutex::new(history), ready: AtomicBool::new(false), tx: Mutex::new(tx.clone()) });

            // on a small or scaled-up screen the window has to end above the taskbar
            let room = app.primary_monitor()?.map_or((1020.0, 700.0), |m| {
                let a = m.work_area().size.to_logical::<f64>(m.scale_factor());
                (a.width - 40.0, a.height - 24.0)
            });
            let main = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Lafz")
                .inner_size(room.0.min(1020.0), room.1.min(700.0))
                .min_inner_size(room.0.min(760.0), room.1.min(520.0))
                .decorations(false)
                .shadow(true)
                .visible(false)
                .build()?;
            if let Some(m) = main.primary_monitor()? {
                let (a, o) = (m.work_area(), main.outer_size()?);
                let mid = |p: i32, all: u32, own: u32| p + (all as i32 - own as i32).max(0) / 2;
                main.set_position(PhysicalPosition::new(mid(a.position.x, a.size.width, o.width), mid(a.position.y, a.size.height, o.height)))?;
            }
            if !std::env::args().any(|a| a == "--hidden") {
                main.show()?;
            }
            WebviewWindowBuilder::new(app, "pill", WebviewUrl::App("pill.html".into()))
                .title("Lafz is listening")
                .inner_size(440.0, 96.0)
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .focusable(false)
                .focused(false)
                .visible(false)
                .build()?;

            let h = app.handle();
            let open = MenuItem::with_id(h, "open", "Open Lafz", true, None::<&str>)?;
            let quit = MenuItem::with_id(h, "quit", "Quit", true, None::<&str>)?;
            let ticks: Vec<_> = SCRIPTS.iter().map(|(id, name, s)| Ok((*s, CheckMenuItem::with_id(h, *id, *name, true, *s == script, None::<&str>)?))).collect::<tauri::Result<_>>()?;
            let menu = Menu::new(h)?;
            menu.append(&open)?;
            menu.append(&PredefinedMenuItem::separator(h)?)?;
            for (_, i) in &ticks {
                menu.append(i)?;
            }
            menu.append(&PredefinedMenuItem::separator(h)?)?;
            menu.append(&quit)?;
            app.manage(Ticks(ticks));
            TrayIconBuilder::with_id("tray")
                .icon(tauri::include_image!("icons/32x32.png"))
                .tooltip("Lafz")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "open" => show_main(app),
                    "quit" => app.exit(0),
                    id => {
                        if let Some(s) = SCRIPTS.iter().find(|s| s.0 == id) {
                            let set = app.state::<App>().settings.lock().unwrap().clone();
                            let _ = apply(app, Settings { script: s.2, ..set });
                            tick_script(app, s.2);
                        }
                    }
                })
                .on_tray_icon_event(|t, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_main(t.app_handle());
                    }
                })
                .build(app)?;

            let handle = h.clone();
            let out = tx.clone();
            std::thread::Builder::new().name("dictation".into()).spawn(move || worker::run(handle, rx, tx))?;
            let out = Mutex::new(out);
            hotkey::watch(move |a| {
                let _ = out.lock().unwrap().send(match a {
                    hotkey::Act::Start => Msg::Start { locked: false },
                    hotkey::Act::Lock => Msg::Lock,
                    hotkey::Act::Stop => Msg::Stop,
                    hotkey::Act::Cancel => Msg::Cancel,
                });
            });
            Ok(())
        })
        .on_window_event(|w, e| {
            // closing the window leaves Lafz in the tray, still listening for the key
            if let WindowEvent::CloseRequested { api, .. } = e {
                if w.label() == "main" {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("Lafz could not start");
}
