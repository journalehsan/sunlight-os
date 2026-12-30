use std::{fs::OpenOptions, io::BufWriter, path::Path, time::Instant};

use rappid_rabbit::{document_canvas::browser_canvas, render::DocumentRenderState};
use serde_json::{json, Value};
use sunlight_ui::{Canvas, Rect, Theme};

use crate::{
    model::{Background, Check, Outcome, Problem, Report, Viewport, Visual},
    resources::Local,
};

pub fn run(
    state: &DocumentRenderState,
    config: &Visual,
    scroll_y: u32,
    output: &Path,
    diff_path: Option<&Path>,
    local: &Local,
    report: &mut Report,
) -> Result<(), Problem> {
    let Viewport { width, height } = report.viewport;
    let fill = match config.background {
        Background::White => 0xffff_ffff,
        Background::Transparent => 0,
    };
    let scroll_y = scroll_y.min(state.current_scene.max_scroll_y(height));
    let mut surface = vec![fill; width as usize * height as usize];
    let started = Instant::now();
    browser_canvas(Rect::new(0, 0, width, height))
        .with_scene(&state.current_scene)
        .with_scroll_y(scroll_y)
        .draw(
            &mut Canvas::new(&mut surface, width, width, height),
            &Theme::sunlight_light(),
        );
    report
        .timings_us
        .insert("cpu_paint", started.elapsed().as_micros());

    let started = Instant::now();
    let mut actual = Vec::with_capacity(surface.len() * 4);
    for argb in surface {
        let [a, r, g, b] = argb.to_be_bytes();
        actual.extend_from_slice(&[r, g, b, a]);
    }
    report
        .timings_us
        .insert("pixel_conversion", started.elapsed().as_micros());
    let started = Instant::now();
    write_png(output, width, height, &actual)?;
    report
        .timings_us
        .insert("actual_png_encode_and_write", started.elapsed().as_micros());
    report.visual = json!({
        "actual": output, "reference": config.reference, "diff": Value::Null,
        "viewport": report.viewport, "scroll_y": scroll_y, "device_scale": 1,
        "background": config.background, "theme": "Sunlight light",
        "fonts": "Rabbit multilingual VecFont roles (Inter, Naskh and Sun Emoji fallback) UiRegular, UiSmall, UiLarge, SerifRegular, MonoRegular",
        "pixel_format": "RGBA8, straight alpha", "canvas_format": "ARGB8888, straight alpha",
        "image_presentation": "settled retained scene",
    });
    let Some(reference) = &config.reference else {
        return Ok(());
    };
    let started = Instant::now();
    let bytes = local.reference(reference)?;
    let mut decoder = png::Decoder::new(bytes.as_slice());
    decoder.set_limits(png::Limits {
        bytes: 48 * 1024 * 1024,
    });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|error| {
        Problem::blocked(format!("invalid expected PNG {reference:?}: {error}"))
    })?;
    let expected_size = (reader.info().width, reader.info().height);
    if expected_size != (width, height) {
        report.visual["comparison"] = json!({
            "status": "size_mismatch", "expected_size": expected_size, "actual_size": [width, height]
        });
        record_comparison(
            report,
            reference,
            Outcome::Fail,
            json!([width, height]),
            Some("reference dimensions differ".into()),
        );
        return Ok(());
    }
    let mut expected = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut expected).map_err(|error| {
        Problem::blocked(format!("cannot decode expected PNG {reference:?}: {error}"))
    })?;
    report.timings_us.insert(
        "reference_png_read_and_decode",
        started.elapsed().as_micros(),
    );
    let (channels, convert): (_, fn(&[u8]) -> [u8; 4]) = match info.color_type {
        png::ColorType::Rgba => (4, |p| [p[0], p[1], p[2], p[3]]),
        png::ColorType::Rgb => (3, |p| [p[0], p[1], p[2], 255]),
        png::ColorType::GrayscaleAlpha => (2, |p| [p[0], p[0], p[0], p[1]]),
        png::ColorType::Grayscale => (1, |p| [p[0], p[0], p[0], 255]),
        png::ColorType::Indexed => {
            return Err(Problem::blocked("expected PNG failed color expansion"))
        }
    };

    let started = Instant::now();
    let mut changed = 0;
    let mut differing = 0;
    let mut max_delta = 0;
    let mut diff = diff_path.map(|_| Vec::with_capacity(actual.len()));
    for (a, b) in actual
        .chunks_exact(4)
        .zip(expected[..info.buffer_size()].chunks_exact(channels))
    {
        let b = convert(b);
        let delta = a
            .iter()
            .zip(b)
            .map(|(a, b)| a.abs_diff(b))
            .max()
            .unwrap_or(0);
        max_delta = max_delta.max(delta);
        changed += usize::from(delta > 0);
        let differs = delta > config.channel_tolerance;
        differing += usize::from(differs);
        if let Some(diff) = &mut diff {
            let color = if differs {
                [255, 0, 255, 255]
            } else {
                [0, 0, 0, 0]
            };
            diff.extend_from_slice(&color);
        }
    }
    let total = width as usize * height as usize;
    let fraction = differing as f64 / total as f64;
    let method = if config.channel_tolerance == 0 && config.max_differing_fraction == 0.0 {
        "exact_rgba"
    } else {
        "max_absolute_rgba_channel_delta"
    };
    let passed = fraction <= config.max_differing_fraction;
    report.visual["comparison"] = json!({
        "status": if passed { "match" } else { "mismatch" },
        "method": method, "total_pixels": total, "changed_pixels_before_tolerance": changed,
        "differing_pixels": differing, "differing_fraction": fraction, "max_channel_delta": max_delta,
        "channel_tolerance": config.channel_tolerance,
        "max_differing_fraction": config.max_differing_fraction,
    });
    report
        .timings_us
        .insert("pixel_compare", started.elapsed().as_micros());

    if let (Some(path), Some(diff)) = (diff_path, diff) {
        let started = Instant::now();
        write_png(path, width, height, &diff)?;
        report
            .timings_us
            .insert("diff_png_encode_and_write", started.elapsed().as_micros());
        report.visual["diff"] = json!(path);
    }
    record_comparison(
        report,
        reference,
        if passed { Outcome::Pass } else { Outcome::Fail },
        report.visual["comparison"].clone(),
        None,
    );
    Ok(())
}

fn record_comparison(
    report: &mut Report,
    reference: &str,
    outcome: Outcome,
    observed: Value,
    detail: Option<String>,
) {
    report.record(Check {
        phase: "visual",
        outcome,
        request: json!({"reference": reference}),
        expected: json!("reference match within configured tolerance"),
        observed,
        detail,
    });
}

fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), Problem> {
    let write = || -> Result<(), Box<dyn std::error::Error>> {
        let file = OpenOptions::new().create_new(true).write(true).open(path)?;
        let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(rgba)?;
        writer.finish()?;
        Ok(())
    };
    write()
        .map_err(|error| Problem::blocked(format!("cannot write PNG {}: {error}", path.display())))
}
