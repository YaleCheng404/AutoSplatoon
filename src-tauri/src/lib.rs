mod commands;

use autosplatoon_core::{
    verified_firmware, ActionQueuePlayer, AppSettings, CompositionTransform, DrawPlan,
    LoadedImage, PixelEdit, PlayerEvent, SerialController, SerialEvent,
};
use parking_lot::Mutex;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, RunEvent};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DrawingProgressPayload {
    current_frame: usize,
    total_frames: usize,
    percent: u8,
    row: u16,
    column: u16,
    elapsed_ms: u64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DrawingStatePayload {
    state: &'static str,
    late_by_ms: Option<u64>,
    elapsed_ms: Option<u64>,
}

pub struct AppState {
    pub settings_path: PathBuf,
    pub settings: Mutex<AppSettings>,
    pub source_image: Mutex<Option<LoadedImage>>,
    pub last_transform: Mutex<Option<CompositionTransform>>,
    pub base_bitmap: Mutex<Option<Vec<u8>>>,
    pub final_bitmap: Mutex<Option<Vec<u8>>>,
    pub last_edits: Mutex<Vec<PixelEdit>>,
    pub current_plan: Mutex<Option<DrawPlan>>,
    pub serial: Arc<SerialController>,
    pub player: Arc<ActionQueuePlayer>,
    pub flash_cancel: Mutex<Option<Arc<AtomicBool>>>,
    pub flashing: Arc<AtomicBool>,
}

impl AppState {
    fn new(app: &AppHandle, settings_path: PathBuf) -> Self {
        let settings = AppSettings::load(&settings_path);

        let player_app = app.clone();
        let serial_holder: Arc<Mutex<Option<Arc<SerialController>>>> = Arc::new(Mutex::new(None));
        let serial_ref = Arc::clone(&serial_holder);

        let player = Arc::new(ActionQueuePlayer::new(move |event| match event {
            PlayerEvent::SendAction(action) => {
                if let Some(serial) = serial_ref.lock().as_ref() {
                    serial.send_action(action);
                }
            }
            PlayerEvent::Progress {
                current_frame,
                total_frames,
                row,
                column,
                elapsed_ms,
            } => {
                let percent = if total_frames == 0 {
                    100
                } else {
                    ((current_frame * 100) / total_frames).min(100) as u8
                };
                let _ = player_app.emit(
                    "drawing:progress",
                    DrawingProgressPayload {
                        current_frame,
                        total_frames,
                        percent,
                        row,
                        column,
                        elapsed_ms,
                    },
                );
            }
            PlayerEvent::TimingOverrun {
                current_frame: _,
                late_by_ms,
            } => {
                let _ = player_app.emit(
                    "drawing:state",
                    DrawingStatePayload {
                        state: "overrun",
                        late_by_ms: Some(late_by_ms),
                        elapsed_ms: None,
                    },
                );
            }
            PlayerEvent::Finished { elapsed_ms } => {
                let _ = player_app.emit(
                    "drawing:state",
                    DrawingStatePayload {
                        state: "finished",
                        late_by_ms: None,
                        elapsed_ms: Some(elapsed_ms),
                    },
                );
            }
            PlayerEvent::Stopped => {
                let _ = player_app.emit(
                    "drawing:state",
                    DrawingStatePayload {
                        state: "stopped",
                        late_by_ms: None,
                        elapsed_ms: None,
                    },
                );
            }
        }));

        let serial_app = app.clone();
        let player_for_serial = Arc::clone(&player);
        let serial = Arc::new(SerialController::new(move |event| match event {
            SerialEvent::StateChanged(snapshot) => {
                if !snapshot.ready && player_for_serial.is_running() {
                    player_for_serial.stop();
                }
                let _ = serial_app.emit("serial:state", snapshot);
            }
            SerialEvent::HidLost => {
                if player_for_serial.is_running() {
                    player_for_serial.stop();
                }
            }
            SerialEvent::Failed(_) => {
                if player_for_serial.is_running() {
                    player_for_serial.stop();
                }
            }
        }));

        *serial_holder.lock() = Some(Arc::clone(&serial));

        Self {
            settings_path,
            settings: Mutex::new(settings),
            source_image: Mutex::new(None),
            last_transform: Mutex::new(None),
            base_bitmap: Mutex::new(None),
            final_bitmap: Mutex::new(None),
            last_edits: Mutex::new(Vec::new()),
            current_plan: Mutex::new(None),
            serial,
            player,
            flash_cancel: Mutex::new(None),
            flashing: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn shutdown_hardware(&self) {
        self.player.stop();
        if let Some(cancel) = self.flash_cancel.lock().take() {
            cancel.store(true, Ordering::SeqCst);
        }
        self.serial.close();
    }
}

pub fn run() {
    // Verify embedded firmware immediately on boot.
    if let Err(err) = verified_firmware() {
        eprintln!("AutoSplatoon firmware integrity check failed: {err}");
        std::process::exit(2);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("AutoSplatoon"));
            let settings_path = config_dir.join("settings.json");
            let state = AppState::new(app.handle(), settings_path);
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::get_samples,
            commands::load_sample,
            commands::import_image_path,
            commands::import_image_bytes,
            commands::process_composition,
            commands::recompute_plan,
            commands::export_png,
            commands::list_serial_ports,
            commands::get_serial_state,
            commands::connect_serial,
            commands::disconnect_serial,
            commands::send_manual_action,
            commands::start_drawing,
            commands::pause_drawing,
            commands::resume_drawing,
            commands::stop_drawing,
            commands::start_flash,
            commands::cancel_flash,
        ])
        .build(tauri::generate_context!())
        .expect("error while building AutoSplatoon")
        .run(|app_handle, event| {
            if matches!(event, RunEvent::Exit | RunEvent::ExitRequested { .. }) {
                if let Some(state) = app_handle.try_state::<AppState>() {
                    state.shutdown_hardware();
                }
            }
        });
}
