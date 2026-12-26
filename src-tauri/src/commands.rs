use crate::AppState;
use autosplatoon_core::flasher::{flash_firmware, FlashProgress};
use autosplatoon_core::{
    apply_pixel_edits, encode_png, fit_to_canvas, list_serial_ports as core_list_ports,
    make_draw_plan, process_image, sample_art, sample_metadata, AppSettings,
    CompositionTransform, LoadedImage, PixelEdit, PlanSummary, ProcessOptions, SerialPortInfo,
    SerialStateSnapshot,
};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleCardPayload {
    pub id: String,
    pub credit: String,
    pub thumbnail_data_url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedImagePayload {
    pub width: u32,
    pub height: u32,
    pub preview_data_url: String,
    pub default_transform: CompositionTransform,
    pub label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessPayload {
    /// 320x120 bytes (38,400 length), each `0` (black) or `255` (white), base64-encoded.
    pub base_bitmap_b64: String,
    pub final_bitmap_b64: String,
    pub otsu_threshold: u8,
    pub plan_summary: PlanSummary,
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.settings.lock().clone()
}

#[tauri::command]
pub fn save_settings(settings: AppSettings, state: State<'_, AppState>) -> Result<AppSettings, String> {
    settings.save(&state.settings_path)?;
    let loaded = AppSettings::load(&state.settings_path);
    *state.settings.lock() = loaded.clone();
    Ok(loaded)
}

#[tauri::command]
pub async fn get_samples() -> Result<Vec<SampleCardPayload>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut cards = Vec::new();
        for meta in sample_metadata() {
            let art = sample_art(meta.id).map_err(|e| e.to_string())?;
            let mut png = Vec::new();
            {
                let mut cursor = std::io::Cursor::new(&mut png);
                let thumb = image::imageops::resize(
                    &art.image,
                    480,
                    180,
                    image::imageops::FilterType::Triangle,
                );
                thumb
                    .write_to(&mut cursor, image::ImageFormat::Png)
                    .map_err(|e| e.to_string())?;
            }
            cards.push(SampleCardPayload {
                id: meta.id.to_string(),
                credit: meta.credit.to_string(),
                thumbnail_data_url: format!("data:image/png;base64,{}", BASE64.encode(png)),
            });
        }
        Ok(cards)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn prepare_loaded_image(loaded: LoadedImage, label: String) -> Result<(LoadedImage, LoadedImagePayload), String> {
    let (width, height) = loaded.dimensions();
    let preview_png = loaded.encode_preview_png().map_err(|e| e.to_string())?;
    let default_transform = fit_to_canvas(width, height);
    Ok((
        loaded,
        LoadedImagePayload {
            width,
            height,
            preview_data_url: format!("data:image/png;base64,{}", BASE64.encode(preview_png)),
            default_transform,
            label,
        },
    ))
}

fn store_loaded_image(
    state: &AppState,
    loaded: LoadedImage,
    payload: LoadedImagePayload,
) -> Result<LoadedImagePayload, String> {
    if state.player.is_running() {
        return Err("Cannot change image while drawing is running".into());
    }
    *state.source_image.lock() = Some(loaded);
    *state.last_transform.lock() = Some(payload.default_transform);
    state.last_edits.lock().clear();
    *state.base_bitmap.lock() = None;
    *state.final_bitmap.lock() = None;
    *state.current_plan.lock() = None;
    Ok(payload)
}

#[tauri::command]
pub async fn load_sample(id: String, state: State<'_, AppState>) -> Result<LoadedImagePayload, String> {
    if state.player.is_running() {
        return Err("Cannot change image while drawing is running".into());
    }
    let id_clone = id.clone();
    let (loaded, payload) = tauri::async_runtime::spawn_blocking(move || {
        let art = sample_art(&id_clone).map_err(|e| e.to_string())?;
        let loaded = LoadedImage::from_rgb(art.image).map_err(|e| e.to_string())?;
        prepare_loaded_image(loaded, id_clone)
    })
    .await
    .map_err(|e| e.to_string())??;
    store_loaded_image(&state, loaded, payload)
}

#[tauri::command]
pub async fn import_image_path(path: String, state: State<'_, AppState>) -> Result<LoadedImagePayload, String> {
    if state.player.is_running() {
        return Err("Cannot change image while drawing is running".into());
    }
    let (loaded, payload) = tauri::async_runtime::spawn_blocking(move || {
        let p = Path::new(&path);
        let label = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("image")
            .to_string();
        let loaded = LoadedImage::from_path(p).map_err(|e| e.to_string())?;
        prepare_loaded_image(loaded, label)
    })
    .await
    .map_err(|e| e.to_string())??;
    store_loaded_image(&state, loaded, payload)
}

#[tauri::command]
pub async fn import_image_bytes(
    bytes: Vec<u8>,
    name: Option<String>,
    state: State<'_, AppState>,
) -> Result<LoadedImagePayload, String> {
    if state.player.is_running() {
        return Err("Cannot change image while drawing is running".into());
    }
    let (loaded, payload) = tauri::async_runtime::spawn_blocking(move || {
        let loaded = LoadedImage::from_bytes(&bytes).map_err(|e| e.to_string())?;
        prepare_loaded_image(loaded, name.unwrap_or_else(|| "image".into()))
    })
    .await
    .map_err(|e| e.to_string())??;
    store_loaded_image(&state, loaded, payload)
}

#[tauri::command]
pub async fn process_composition(
    transform: CompositionTransform,
    options: ProcessOptions,
    edits: Vec<PixelEdit>,
    start_row: usize,
    start_col: usize,
    interval_ms: u32,
    save_when_finished: bool,
    state: State<'_, AppState>,
) -> Result<ProcessPayload, String> {
    let source = state
        .source_image
        .lock()
        .clone()
        .ok_or_else(|| "No image loaded".to_string())?;

    let edits_clone = edits.clone();
    let (base_bitmap, final_bitmap, otsu_threshold, plan) =
        tauri::async_runtime::spawn_blocking(move || {
            let result = process_image(&source, transform, &options).map_err(|e| e.to_string())?;
            let final_bitmap = apply_pixel_edits(&result.bitmap, &edits_clone);
            let plan = make_draw_plan(
                &final_bitmap,
                start_row,
                start_col,
                interval_ms.clamp(1, 5000),
                save_when_finished,
            )
            .map_err(|e| e.to_string())?;
            Ok::<_, String>((result.bitmap, final_bitmap, result.otsu_threshold, plan))
        })
        .await
        .map_err(|e| e.to_string())??;

    let plan_summary = plan.summary();
    let base_bitmap_b64 = BASE64.encode(&base_bitmap);
    let final_bitmap_b64 = BASE64.encode(&final_bitmap);

    *state.last_transform.lock() = Some(transform);
    *state.base_bitmap.lock() = Some(base_bitmap);
    *state.final_bitmap.lock() = Some(final_bitmap);
    *state.last_edits.lock() = edits;
    *state.current_plan.lock() = Some(plan);

    Ok(ProcessPayload {
        base_bitmap_b64,
        final_bitmap_b64,
        otsu_threshold,
        plan_summary,
    })
}

#[tauri::command]
pub fn recompute_plan(
    edits: Option<Vec<PixelEdit>>,
    start_row: usize,
    start_col: usize,
    interval_ms: u32,
    save_when_finished: bool,
    state: State<'_, AppState>,
) -> Result<PlanSummary, String> {
    let base = state
        .base_bitmap
        .lock()
        .clone()
        .ok_or_else(|| "No processed image yet".to_string())?;

    let active_edits = match edits {
        Some(list) => {
            *state.last_edits.lock() = list.clone();
            list
        }
        None => state.last_edits.lock().clone(),
    };

    let final_bitmap = apply_pixel_edits(&base, &active_edits);
    let plan = make_draw_plan(
        &final_bitmap,
        start_row,
        start_col,
        interval_ms.clamp(1, 5000),
        save_when_finished,
    )
    .map_err(|e| e.to_string())?;
    let summary = plan.summary();
    *state.final_bitmap.lock() = Some(final_bitmap);
    *state.current_plan.lock() = Some(plan);
    Ok(summary)
}

#[tauri::command]
pub fn export_png(path: String, state: State<'_, AppState>) -> Result<(), String> {
    let bitmap = state
        .final_bitmap
        .lock()
        .clone()
        .ok_or_else(|| "No image ready to export".to_string())?;
    let png = encode_png(&bitmap).map_err(|e| e.to_string())?;
    std::fs::write(&path, png).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn list_serial_ports() -> Vec<SerialPortInfo> {
    core_list_ports()
}

#[tauri::command]
pub fn get_serial_state(state: State<'_, AppState>) -> SerialStateSnapshot {
    state.serial.snapshot()
}

#[tauri::command]
pub fn connect_serial(port: String, state: State<'_, AppState>) -> Result<(), String> {
    if state.flashing.load(Ordering::SeqCst) {
        return Err("Cannot connect while firmware flashing is in progress".into());
    }
    state.serial.open(port);
    Ok(())
}

#[tauri::command]
pub fn disconnect_serial(state: State<'_, AppState>) {
    state.player.stop();
    state.serial.close();
}

#[tauri::command]
pub fn send_manual_action(action: u64, state: State<'_, AppState>) {
    if state.player.is_running() {
        return;
    }
    state.serial.send_action(action);
}

#[tauri::command]
pub fn start_drawing(
    start_row: usize,
    start_col: usize,
    interval_ms: u32,
    save_when_finished: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PlanSummary, String> {
    if state.flashing.load(Ordering::SeqCst) {
        return Err("Cannot draw while firmware flashing is in progress".into());
    }
    let serial = state.serial.snapshot();
    if !serial.ready || !serial.hid_active {
        return Err("Switch controller is not paired yet".into());
    }
    let bitmap = state
        .final_bitmap
        .lock()
        .clone()
        .ok_or_else(|| "No processed image available".to_string())?;
    let plan = make_draw_plan(
        &bitmap,
        start_row,
        start_col,
        interval_ms.clamp(20, 500),
        save_when_finished,
    )
    .map_err(|e| e.to_string())?;
    let summary = plan.summary();
    *state.current_plan.lock() = Some(plan.clone());
    state.player.start(plan);
    let _ = app.emit(
        "drawing:state",
        serde_json::json!({ "state": "running" }),
    );
    Ok(summary)
}

#[tauri::command]
pub fn pause_drawing(app: AppHandle, state: State<'_, AppState>) {
    state.player.pause();
    let _ = app.emit(
        "drawing:state",
        serde_json::json!({ "state": "paused" }),
    );
}

#[tauri::command]
pub fn resume_drawing(app: AppHandle, state: State<'_, AppState>) {
    state.player.resume();
    let _ = app.emit(
        "drawing:state",
        serde_json::json!({ "state": "running" }),
    );
}

#[tauri::command]
pub fn stop_drawing(state: State<'_, AppState>) {
    state.player.stop();
}

#[tauri::command]
pub fn start_flash(
    port: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if state.flashing.load(Ordering::SeqCst) {
        return Err("Flashing is already running".into());
    }
    if state.player.is_running() {
        state.player.stop();
    }
    state.serial.close_and_wait(std::time::Duration::from_secs(1));

    let cancel = Arc::new(AtomicBool::new(false));
    *state.flash_cancel.lock() = Some(Arc::clone(&cancel));
    state.flashing.store(true, Ordering::SeqCst);

    let flashing_flag = Arc::clone(&state.flashing);
    std::thread::Builder::new()
        .name("autosplatoon-flash".into())
        .spawn(move || {
            // Brief settle delay after OS serial handle release before espflash opens it.
            std::thread::sleep(std::time::Duration::from_millis(50));
            let res = flash_firmware(&port, Arc::clone(&cancel), |progress| {
                let _ = app.emit("flash:progress", progress);
            });
            flashing_flag.store(false, Ordering::SeqCst);
            if let Err(err) = res {
                let is_canceled = matches!(err, autosplatoon_core::flasher::FlashError::Canceled);
                let msg = err.to_string();
                let _ = app.emit(
                    "flash:progress",
                    FlashProgress {
                        percent: 0,
                        log_line: Some(msg.clone()),
                        done: true,
                        success: false,
                        canceled: is_canceled,
                        error: Some(msg),
                    },
                );
            }
        })
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
pub fn cancel_flash(state: State<'_, AppState>) {
    if let Some(cancel) = state.flash_cancel.lock().as_ref() {
        cancel.store(true, Ordering::SeqCst);
    }
}
