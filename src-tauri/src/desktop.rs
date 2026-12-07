//! A hidden window keeps its workers. Explicit quit cancels and lets durable
//! operations stop before process exit. Power requests live on one OS thread.
use crate::{global_catalog::Workspace, jobs::JobManager};
use serde::Serialize;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

const TRAY: &str = "lumina-background";
#[derive(Default)]
pub struct Desktop {
    tray_available: AtomicBool,
    exiting: AtomicBool,
    monitor_end: AtomicBool,
    sleep_prevented: AtomicBool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    tray_available: bool,
    working: bool,
    exiting: bool,
    hidden: bool,
    sleep_prevented: bool,
}
#[derive(Default)]
struct Awake {
    active: bool,
}
impl Awake {
    fn update(&mut self, needed: bool) -> bool {
        if needed == self.active {
            return self.active;
        }
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Power::{
                SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
            };
            // Do not request ES_DISPLAY_REQUIRED: the screen may switch off.
            let flags = ES_CONTINUOUS | if needed { ES_SYSTEM_REQUIRED } else { 0 };
            if unsafe { SetThreadExecutionState(flags) } != 0 {
                self.active = needed;
            }
        }
        self.active
    }
}
impl Drop for Awake {
    fn drop(&mut self) {
        self.update(false);
    }
}

pub fn show(app: &AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or("A janela do Lumina não está disponível.")?;
    window
        .show()
        .map_err(|_| "Não foi possível mostrar a janela do Lumina.")?;
    window
        .unminimize()
        .map_err(|_| "Não foi possível restaurar a janela do Lumina.")?;
    window
        .set_focus()
        .map_err(|_| "Não foi possível trazer o Lumina para frente.".into())
}
pub fn request_quit(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<Desktop>();
    if state.exiting.swap(true, Ordering::AcqRel) {
        return Ok(());
    }
    let _ = show(app);
    let app_handle = app.clone();
    if std::thread::Builder::new()
        .name("lumina-desktop-exit".into())
        .spawn(move || {
            let global = app_handle.state::<Arc<Workspace>>();
            let manager = app_handle.state::<JobManager>();
            global.request_stop();
            crate::discovery_work::cancel();
            manager.shutdown(Duration::ZERO);
            let deadline = Instant::now() + Duration::from_secs(60);
            while (global.has_work() || global.has_pending_login() || manager.has_active())
                && Instant::now() < deadline
            {
                std::thread::sleep(Duration::from_millis(100));
            }
            if global.has_work() || manager.has_active() {
                crate::diagnostics::append(
                    "desktop_exit",
                    "durable_work_interrupted_after_timeout",
                );
            }
            app_handle.exit(0);
        })
        .is_err()
    {
        state.exiting.store(false, Ordering::Release);
        return Err("Não foi possível iniciar o encerramento. Tente sair novamente.".into());
    }
    Ok(())
}
pub fn window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    if window.label() != "main" {
        return;
    }
    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        let app = window.app_handle();
        let state = app.state::<Desktop>();
        if state.exiting.load(Ordering::Acquire) {
            return;
        }
        if state.tray_available.load(Ordering::Acquire) {
            if window.hide().is_err() {
                crate::diagnostics::append("desktop_hide", "window_hide_failed");
            }
        } else {
            let _ = request_quit(app);
        }
    }
}
pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let result = (|| -> tauri::Result<()> {
        let open = MenuItem::with_id(app, "lumina-show", "Abrir Lumina", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "lumina-quit", "Sair do Lumina", true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&open, &quit])?;
        let mut tray = TrayIconBuilder::with_id(TRAY)
            .tooltip("Lumina — pronto")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| match event.id.as_ref() {
                "lumina-show" => {
                    let _ = show(app);
                }
                "lumina-quit" => {
                    let _ = request_quit(app);
                }
                _ => {}
            })
            .on_tray_icon_event(|tray, event| {
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    }
                ) {
                    let _ = show(tray.app_handle());
                }
            });
        if let Some(icon) = app.default_window_icon() {
            tray = tray.icon(icon.clone());
        } else {
            let mut rgba = vec![0u8; 32 * 32 * 4];
            for y in 0..32 {
                for x in 0..32 {
                    let i = (y * 32 + x) * 4;
                    let mark = (8..=11).contains(&x) && (7..=24).contains(&y)
                        || (8..=24).contains(&x) && (21..=24).contains(&y);
                    rgba[i..i + 4].copy_from_slice(if mark {
                        &[235, 244, 238, 255]
                    } else {
                        &[44, 114, 87, 255]
                    });
                }
            }
            tray = tray.icon(tauri::image::Image::new_owned(rgba, 32, 32));
        }
        tray.build(app)?;
        Ok(())
    })();
    let ready = result.is_ok();
    app.state::<Desktop>()
        .tray_available
        .store(ready, Ordering::Release);
    if !ready {
        crate::diagnostics::append("desktop_tray", "unavailable_close_will_exit");
    }
    let handle = app.handle().clone();
    std::thread::Builder::new()
        .name("lumina-power-monitor".into())
        .spawn(move || {
            let mut awake = Awake::default();
            let mut previous = None;
            let state = handle.state::<Desktop>();
            while !state.monitor_end.load(Ordering::Acquire) {
                let working = handle.state::<Arc<Workspace>>().has_work()
                    || handle.state::<JobManager>().has_active();
                state
                    .sleep_prevented
                    .store(awake.update(working), Ordering::Release);
                if previous != Some(working) {
                    previous = Some(working);
                    if let Some(tray) = handle.tray_by_id(TRAY) {
                        let _ = tray.set_tooltip(Some(if working {
                            "Lumina — tarefa em andamento"
                        } else {
                            "Lumina — pronto"
                        }));
                    }
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            awake.update(false);
            state.sleep_prevented.store(false, Ordering::Release);
        })?;
    let maintenance_handle = app.handle().clone();
    std::thread::Builder::new().name("lumina-maintenance-monitor".into()).spawn(move||{
        use tauri_plugin_notification::NotificationExt;
        let mut scheduled=Instant::now();
        while !maintenance_handle.state::<Desktop>().monitor_end.load(Ordering::Acquire) {
            let global=maintenance_handle.state::<Arc<Workspace>>();
            if !maintenance_handle.state::<Desktop>().exiting.load(Ordering::Acquire) {
                let _=global.collect_task_notices();
                let hidden=maintenance_handle.get_webview_window("main").and_then(|w|w.is_visible().ok()).is_some_and(|v|!v);
                if hidden {
                    if let Ok(Some(batch))=global.notification_batch(){
                        let body=format!("{} etapas concluídas; {} etapas precisam da sua atenção. Abra o Lumina para conferir os avisos.",batch.completed,batch.attention);
                        let result=maintenance_handle.notification().builder().title("Lumina — andamento das tarefas").body(body).show();
                        global.notification_delivery(result.err().as_ref().map(|_|"O Windows não aceitou o aviso. Os resultados continuam disponíveis nos avisos do Lumina."));
                    }
                }
                if scheduled.elapsed()>=Duration::from_secs(30) && !maintenance_handle.state::<JobManager>().has_active() {
                    scheduled=Instant::now();
                    if let Ok(Some(id))=global.periodic_catalog_backup(){
                        let worker=global.inner().clone();
                        tauri::async_runtime::spawn_blocking(move||worker.execute_catalog_backup(&id));
                    } else if let Ok(Some(id))=global.periodic_integrity(){
                        let work=global.inner().clone();
                        tauri::async_runtime::spawn_blocking(move||work.execute_integrity(&id));
                    }
                }
            }
            for _ in 0..12 {if maintenance_handle.state::<Desktop>().monitor_end.load(Ordering::Acquire){break;}std::thread::sleep(Duration::from_millis(250));}
        }
    })?;
    Ok(())
}
pub fn stopped(app: &AppHandle) {
    app.state::<Desktop>()
        .monitor_end
        .store(true, Ordering::Release);
    app.state::<Arc<Workspace>>().request_stop();
}

#[tauri::command]
pub fn desktop_status(app: AppHandle) -> Status {
    let state = app.state::<Desktop>();
    Status {
        tray_available: state.tray_available.load(Ordering::Acquire),
        working: app.state::<Arc<Workspace>>().has_work() || app.state::<JobManager>().has_active(),
        exiting: state.exiting.load(Ordering::Acquire),
        hidden: app
            .get_webview_window("main")
            .and_then(|w| w.is_visible().ok())
            .is_some_and(|v| !v),
        sleep_prevented: state.sleep_prevented.load(Ordering::Acquire),
    }
}
#[tauri::command]
pub fn hide_desktop(app: AppHandle) -> Result<(), String> {
    if !app
        .state::<Desktop>()
        .tray_available
        .load(Ordering::Acquire)
    {
        return Err(
            "A bandeja não está disponível. Mantenha a janela aberta para acompanhar o trabalho."
                .into(),
        );
    }
    app.get_webview_window("main")
        .ok_or("Janela não disponível.")?
        .close()
        .map_err(|_| "Não foi possível ocultar o Lumina.".into())
}
#[tauri::command]
pub fn show_desktop(app: AppHandle) -> Result<(), String> {
    show(&app)
}
#[tauri::command]
pub fn quit_desktop(app: AppHandle) -> Result<(), String> {
    request_quit(&app)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn windows_sleep_request_keeps_system_awake_without_requesting_display() {
        use windows_sys::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
        };
        let mut awake = Awake::default();
        assert!(awake.update(true));
        let flags = unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        assert_ne!(flags & ES_SYSTEM_REQUIRED, 0);
        assert_eq!(flags & ES_DISPLAY_REQUIRED, 0);
        assert!(!awake.update(false));
        let flags = unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        assert_eq!(flags & ES_SYSTEM_REQUIRED, 0);
    }
}
