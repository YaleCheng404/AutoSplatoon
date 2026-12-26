pub mod flasher;
pub mod image_processor;
pub mod input;
pub mod planner;
pub mod player;
pub mod samples;
pub mod serial;
pub mod settings;

pub use flasher::{
    verified_firmware, FlashError, FlashProgress, EXPECTED_FIRMWARE_LEN, EXPECTED_FIRMWARE_SHA256,
};
pub use image_processor::{
    apply_pixel_edits, compute_otsu_threshold, encode_png, fit_to_canvas, process_image,
    CompositionTransform, HalftoneSize, LoadedImage, PixelEdit, Preset, ProcessOptions,
    ProcessedResult, CANVAS_HEIGHT, CANVAS_LEN, CANVAS_WIDTH, RENDER_SCALE,
};
pub use input::controller_packet;
pub use planner::{make_draw_plan, ActionFrame, DrawPlan, PlanSummary};
pub use player::{ActionQueuePlayer, PlayerEvent};
pub use samples::{decode_svg_image, sample_art, sample_metadata, SampleArt, SampleMeta};
pub use serial::{
    list_serial_ports, HandshakeStage, ProtocolState, SerialController, SerialEvent,
    SerialPortInfo, SerialStateSnapshot,
};
pub use settings::{AppSettings, LanguagePreference, ThemePreference};
