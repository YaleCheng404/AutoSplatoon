use autosplatoon_core::{
    apply_pixel_edits, apply_validated_edits, fit_to_canvas, make_draw_plan_canvas,
    normalize_pixel_edits, process_image, summarize_draw_plan_canvas, HalftoneSize, LoadedImage,
    PixelEdit, Preset, ProcessOptions, ProtocolState, CANVAS_HEIGHT, CANVAS_LEN, CANVAS_WIDTH,
};
use autosplatoon_protocol::switch1_pro::encode_input_report_30;
use autosplatoon_protocol::switch2_pro::Switch2InputState;
use autosplatoon_protocol::{
    controller_packet, UartSession, UartStep, BTN_A, BTN_B, DPAD_R, DPAD_U, NO_INPUT,
};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn plan_checksum(plan: &autosplatoon_core::DrawPlan) -> String {
    let mut hasher = Sha256::new();
    hasher.update(plan.black_pixels.to_le_bytes());
    hasher.update(plan.skipped_pixels.to_le_bytes());
    hasher.update(plan.duration_ms.to_le_bytes());
    hasher.update((plan.frames.len() as u64).to_le_bytes());
    for f in &plan.frames {
        hasher.update(f.action.to_le_bytes());
        hasher.update(f.duration_ms.to_le_bytes());
        hasher.update(f.row.to_le_bytes());
        hasher.update(f.column.to_le_bytes());
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn bench_median_us(warmup: usize, samples: usize, mut f: impl FnMut()) -> f64 {
    for _ in 0..warmup {
        f();
    }
    let mut times = Vec::with_capacity(samples);
    for _ in 0..samples {
        let t0 = Instant::now();
        f();
        times.push(t0.elapsed().as_secs_f64() * 1_000_000.0);
    }
    times.sort_by(|a, b| a.total_cmp(b));
    let mid = times.len() / 2;
    let med = if times.len() % 2 == 1 {
        times[mid]
    } else {
        (times[mid - 1] + times[mid]) * 0.5
    };
    (med * 10.0).round() / 10.0
}

fn make_deterministic_edits() -> Vec<PixelEdit> {
    let mut edits = Vec::with_capacity(2000);
    let mut state: u32 = 0x1234_5678;
    for i in 0..2000usize {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let (x, y) = if i < 50 {
            // Intentionally out-of-bounds entries to mirror untrusted outer-entry payloads.
            ((CANVAS_WIDTH + (i % 17)) as u16, (CANVAS_HEIGHT + (i % 9)) as u16)
        } else {
            (
                ((state >> 8) as usize % CANVAS_WIDTH) as u16,
                ((state >> 18) as usize % CANVAS_HEIGHT) as u16,
            )
        };
        let value = if (state & 1) == 0 { 0 } else { 255 };
        edits.push(PixelEdit { x, y, value });
    }
    edits
}

fn main() {
    let json_mode = std::env::args().any(|a| a == "--json");
    let photo_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/fruits.jpg");
    let photo = LoadedImage::from_path(&photo_path).expect("tests/data/fruits.jpg must load");
    let (w, h) = photo.dimensions();
    let tf = fit_to_canvas(w, h);

    let opts_line_art = ProcessOptions {
        preset: Preset::LineArt,
        ..Default::default()
    };
    let opts_ink_xdog = ProcessOptions {
        preset: Preset::InkXDog,
        ..Default::default()
    };
    let opts_threshold = ProcessOptions {
        preset: Preset::Threshold,
        ..Default::default()
    };
    let opts_atkinson = ProcessOptions {
        preset: Preset::Atkinson,
        ..Default::default()
    };
    let opts_halftone = ProcessOptions {
        preset: Preset::Halftone,
        halftone_size: HalftoneSize::Matrix8,
        ..Default::default()
    };

    let res_line_art = process_image(&photo, tf, &opts_line_art).expect("line art");
    let res_ink_xdog = process_image(&photo, tf, &opts_ink_xdog).expect("ink xdog");
    let res_threshold = process_image(&photo, tf, &opts_threshold).expect("threshold");
    let res_atkinson = process_image(&photo, tf, &opts_atkinson).expect("atkinson");
    let res_halftone = process_image(&photo, tf, &opts_halftone).expect("halftone");

    let base_bitmap = res_line_art.bitmap.clone();
    let base_canvas: Box<[u8; CANVAS_LEN]> = base_bitmap
        .clone()
        .try_into()
        .expect("line art bitmap must match canvas size");
    let raw_edits = make_deterministic_edits();
    let validated_edits = normalize_pixel_edits(&raw_edits);
    let edited_bitmap = apply_pixel_edits(&base_bitmap, &raw_edits);
    let plan = make_draw_plan_canvas(&base_canvas, 0, 0, 40, true).expect("draw plan");
    assert_eq!(
        summarize_draw_plan_canvas(&base_canvas, 0, 0, 40, true).expect("summary"),
        plan.summary()
    );

    let checksums = [
        ("preset.line_art", sha256_hex(&res_line_art.bitmap)),
        ("preset.ink_xdog", sha256_hex(&res_ink_xdog.bitmap)),
        ("preset.threshold", sha256_hex(&res_threshold.bitmap)),
        ("preset.atkinson", sha256_hex(&res_atkinson.bitmap)),
        ("preset.halftone", sha256_hex(&res_halftone.bitmap)),
        ("edits.2k", sha256_hex(&edited_bitmap)),
        ("plan.full", plan_checksum(&plan)),
    ];

    let actions = [NO_INPUT, BTN_A, BTN_B, DPAD_R, DPAD_U | DPAD_R | BTN_A];
    let mut ready_chunk = [0x00u8; 100];
    ready_chunk[17] = 0x90;
    ready_chunk[63] = 0x90;

    let benchmarks = [
        (
            "rust.image.line_art",
            bench_median_us(3, 11, || {
                black_box(process_image(black_box(&photo), black_box(tf), black_box(&opts_line_art)).unwrap());
            }),
        ),
        (
            "rust.image.ink_xdog",
            bench_median_us(3, 11, || {
                black_box(process_image(black_box(&photo), black_box(tf), black_box(&opts_ink_xdog)).unwrap());
            }),
        ),
        (
            "rust.image.threshold",
            bench_median_us(3, 11, || {
                black_box(process_image(black_box(&photo), black_box(tf), black_box(&opts_threshold)).unwrap());
            }),
        ),
        (
            "rust.image.atkinson",
            bench_median_us(3, 15, || {
                black_box(process_image(black_box(&photo), black_box(tf), black_box(&opts_atkinson)).unwrap());
            }),
        ),
        (
            "rust.image.halftone",
            bench_median_us(3, 15, || {
                black_box(process_image(black_box(&photo), black_box(tf), black_box(&opts_halftone)).unwrap());
            }),
        ),
        (
            "rust.image.apply_edits_2k",
            bench_median_us(5, 21, || {
                for _ in 0..100 {
                    black_box(apply_validated_edits(black_box(&base_canvas), black_box(&validated_edits)));
                }
            }),
        ),
        (
            "rust.planner.summarize_full",
            bench_median_us(5, 21, || {
                for _ in 0..100 {
                    black_box(summarize_draw_plan_canvas(black_box(&base_canvas), 0, 0, 40, true).unwrap());
                }
            }),
        ),
        (
            "rust.planner.make_plan_full",
            bench_median_us(3, 11, || {
                for _ in 0..5 {
                    black_box(make_draw_plan_canvas(black_box(&base_canvas), 0, 0, 40, true).unwrap());
                }
            }),
        ),
        (
            "rust.protocol.packet_roundtrip_100k",
            bench_median_us(3, 11, || {
                let mut session = UartSession::new();
                session.feed_byte(0xff);
                session.feed_byte(0x44);
                session.feed_byte(0xee);
                let mut acc = 0u64;
                for i in 0..100_000usize {
                    let pkt = controller_packet(black_box(actions[i % actions.len()]));
                    let mut step = UartStep::None;
                    for b in pkt {
                        step = session.feed_byte(b);
                    }
                    if let UartStep::Input(input) = step {
                        let r30 = encode_input_report_30(i as u8, &input);
                        let s2 = Switch2InputState::from_controller_input(&input);
                        acc = acc.wrapping_add(u64::from(r30[2]) + u64::from(s2.buttons_lo));
                    }
                }
                black_box(acc);
            }),
        ),
        (
            "rust.serial.ready_stream_100k",
            bench_median_us(3, 15, || {
                let mut proto = ProtocolState::new();
                proto.ready = true;
                let now = Instant::now();
                let mut hits = 0u64;
                for _ in 0..1_000 {
                    let step = proto.on_bytes(black_box(&ready_chunk), now);
                    hits += u64::from(!matches!(step, autosplatoon_core::serial::ProtocolStep::None));
                }
                black_box(hits);
            }),
        ),
    ];

    if json_mode {
        print!("{{\"benchmarks\":{{");
        for (i, (name, val)) in benchmarks.iter().enumerate() {
            if i > 0 {
                print!(",");
            }
            print!("\"{name}\":{val:.1}");
        }
        print!("}},\"checksums\":{{");
        for (i, (name, sum)) in checksums.iter().enumerate() {
            if i > 0 {
                print!(",");
            }
            print!("\"{name}\":\"{sum}\"");
        }
        println!("}}}}");
    } else {
        println!("AutoSplatoon Rust perf_guard (median microseconds)");
        for (name, val) in &benchmarks {
            println!("  {name:<38} {val:>10.1} us");
        }
        println!("Checksums:");
        for (name, sum) in &checksums {
            println!("  {name:<20} {sum}");
        }
    }
}
