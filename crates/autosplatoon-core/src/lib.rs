pub mod flasher;
pub mod image_processor;
pub mod input;
pub mod planner;
pub mod player;
pub mod samples;
pub mod serial;
pub mod settings;

pub use flasher::{verified_firmware, FlashError, FlashProgress, VerifiedFirmwares};
pub use image_processor::{
    apply_pixel_edits, apply_validated_edits, encode_png, encode_png_canvas, fit_to_canvas,
    normalize_pixel_edits, process_image, CompositionTransform, HalftoneSize, LoadedImage,
    PixelEdit, Preset, ProcessOptions, ProcessedResult, ValidatedPixelEdit, CANVAS_HEIGHT,
    CANVAS_LEN, CANVAS_WIDTH,
};
pub use input::controller_packet;
pub use planner::{
    make_draw_plan, make_draw_plan_canvas, summarize_draw_plan, summarize_draw_plan_canvas,
    summarize_draw_plan_with_size, ActionFrame, DrawPlan, PlanSummary,
};
pub use player::{ActionQueuePlayer, PlayerEvent};
pub use samples::{decode_svg_image, sample_art, sample_metadata, SampleArt, SampleMeta};
pub use serial::{
    list_serial_ports, HandshakeStage, ProtocolState, SerialController, SerialEvent,
    SerialPortInfo, SerialStateSnapshot,
};
pub use settings::{
    AppSettings, LanguagePreference, ThemePreference, MAX_INTERVAL_MS, MIN_INTERVAL_MS,
};
