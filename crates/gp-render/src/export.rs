// SPDX-FileCopyrightText: 2026 RustGreasePencil Contributors
//
// SPDX-License-Identifier: GPL-2.0-or-later

//! Animation & multi-frame export pipelines:
//! - Pure-Rust Animated GIF (`.gif`) with NeuQuant palette quantization
//! - Video export (`.mp4` H.264 / `.webm` VP9) streaming raw RGBA directly into `ffmpeg`
//! - PNG Image Sequence (`frame_0001.png` ...)
//! - Sprite Sheet (`.png` grid + `.atlas.json` metadata for game engines)

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use gp_core::GpProject;
use serde::Serialize;

use crate::camera::ViewportCamera;
use crate::software::{encode_png, render_scene_rgba};

/// Common options for exporting full timeline animations.
#[derive(Debug, Clone)]
pub struct AnimationExportOptions {
    pub width: u32,
    pub height: u32,
    pub frame_start: i32,
    pub frame_end: i32,
    pub fps: f32,
    pub show_grid: bool,
    pub transparent_bg: bool,
}

impl AnimationExportOptions {
    pub fn from_project(project: &GpProject, width: u32, height: u32, show_grid: bool) -> Self {
        Self {
            width: width.clamp(32, 3840),
            height: height.clamp(32, 2160),
            frame_start: project.timeline.frame_start,
            frame_end: project.timeline.frame_end.max(project.timeline.frame_start),
            fps: project.timeline.fps.clamp(1.0, 60.0),
            show_grid,
            transparent_bg: false,
        }
    }

    pub fn frame_count(&self) -> usize {
        ((self.frame_end - self.frame_start) + 1).max(1) as usize
    }
}

fn prepare_project_for_export(project: &GpProject, transparent_bg: bool) -> GpProject {
    let mut p = project.clone();
    if transparent_bg {
        p.grease_pencil.background_color[3] = 0.0;
    }
    p
}

/// Export the timeline animation as a looping pure-Rust Animated GIF (`.gif`).
pub fn export_gif(
    project: &GpProject,
    camera: &ViewportCamera,
    path: &Path,
    opts: &AnimationExportOptions,
) -> Result<usize, String> {
    let w = opts.width.clamp(32, 2048) as u16;
    let h = opts.height.clamp(32, 2048) as u16;
    let proj = prepare_project_for_export(project, false);

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }

    let file = File::create(path).map_err(|e| format!("Failed to create {}: {e}", path.display()))?;
    let mut encoder = gif::Encoder::new(file, w, h, &[])
        .map_err(|e| format!("GIF encoder init failed: {e}"))?;
    encoder
        .set_repeat(gif::Repeat::Infinite)
        .map_err(|e| format!("GIF repeat failed: {e}"))?;

    // GIF frame delay is in centiseconds (1/100 s)
    let delay_cs = ((100.0 / opts.fps.max(1.0)).round() as u16).max(2);
    let mut count = 0usize;

    for f in opts.frame_start..=opts.frame_end {
        let mut rgba = render_scene_rgba(&proj, camera, f, w as u32, h as u32, opts.show_grid);
        let mut frame = gif::Frame::from_rgba_speed(w, h, &mut rgba, 10);
        frame.delay = delay_cs;
        frame.dispose = gif::DisposalMethod::Keep;
        encoder
            .write_frame(&frame)
            .map_err(|e| format!("GIF frame {f} encode failed: {e}"))?;
        count += 1;
    }

    Ok(count)
}

/// Export the timeline animation as `.mp4` (H.264 `yuv420p`) or `.webm` (VP9) by streaming
/// rendered RGBA frames directly into `ffmpeg` stdin (no temporary frame files required).
pub fn export_video(
    project: &GpProject,
    camera: &ViewportCamera,
    path: &Path,
    opts: &AnimationExportOptions,
) -> Result<usize, String> {
    // H.264 yuv420p requires even dimensions
    let w = (opts.width.clamp(32, 3840) / 2) * 2;
    let h = (opts.height.clamp(32, 2160) / 2) * 2;
    let is_webm = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("webm"))
        .unwrap_or(false);

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }

    let proj = prepare_project_for_export(project, is_webm && opts.transparent_bg);
    let size_arg = format!("{w}x{h}");
    let fps_arg = format!("{:.3}", opts.fps);

    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-f",
        "rawvideo",
        "-vcodec",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-s",
        &size_arg,
        "-r",
        &fps_arg,
        "-i",
        "pipe:0",
    ]);

    if is_webm {
        let pix_fmt = if opts.transparent_bg { "yuva420p" } else { "yuv420p" };
        cmd.args([
            "-c:v", "libvpx-vp9", "-b:v", "0", "-crf", "26", "-pix_fmt", pix_fmt,
        ]);
    } else {
        cmd.args([
            "-c:v", "libx264", "-crf", "18", "-preset", "medium", "-pix_fmt", "yuv420p",
            "-movflags", "+faststart",
        ]);
    }

    cmd.arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| {
        format!(
            "Failed to launch `ffmpeg` ({e}). Install ffmpeg and ensure it is on PATH to export MP4/WebM video (GIF and PNG Sequence work without ffmpeg)."
        )
    })?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Failed to open ffmpeg stdin".to_string())?;

    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 16);
    let all_frames: Vec<i32> = (opts.frame_start..=opts.frame_end).collect();
    let mut count = 0usize;

    for chunk in all_frames.chunks(threads * 2) {
        let rendered: Vec<Vec<u8>> = std::thread::scope(|s| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|&f| {
                    let proj_ref = &proj;
                    let cam_ref = camera;
                    let grid = opts.show_grid;
                    s.spawn(move || render_scene_rgba(proj_ref, cam_ref, f, w, h, grid))
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("frame render thread panicked"))
                .collect()
        });
        for rgba in rendered {
            stdin
                .write_all(&rgba)
                .map_err(|e| format!("Failed streaming frame {} to ffmpeg: {e}", count + 1))?;
            count += 1;
        }
    }
    drop(stdin);

    let output = child
        .wait_with_output()
        .map_err(|e| format!("ffmpeg wait failed: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: String = stderr
            .lines()
            .rev()
            .take(6)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        return Err(format!("ffmpeg exited with {}: {tail}", output.status));
    }

    Ok(count)
}

/// Export every frame in `frame_start..=frame_end` as numbered PNG files (`frame_0001.png` ...).
pub fn export_png_sequence(
    project: &GpProject,
    camera: &ViewportCamera,
    dir: &Path,
    opts: &AnimationExportOptions,
) -> Result<usize, String> {
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to create directory {}: {e}", dir.display()))?;
    let proj = prepare_project_for_export(project, opts.transparent_bg);

    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 16);
    let all_frames: Vec<i32> = (opts.frame_start..=opts.frame_end).collect();
    let mut count = 0usize;

    for chunk in all_frames.chunks(threads * 2) {
        let results: Vec<Result<(), String>> = std::thread::scope(|s| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|&f| {
                    let proj_ref = &proj;
                    let cam_ref = camera;
                    let dir_ref = dir;
                    let w = opts.width;
                    let h = opts.height;
                    let grid = opts.show_grid;
                    s.spawn(move || {
                        let rgba = render_scene_rgba(proj_ref, cam_ref, f, w, h, grid);
                        let bytes = encode_png(&rgba, w, h)
                            .map_err(|e| format!("PNG encode failed on frame {f}: {e}"))?;
                        let filename = format!("frame_{:04}.png", f.max(0));
                        std::fs::write(dir_ref.join(filename), bytes).map_err(|e| e.to_string())
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("png sequence thread panicked"))
                .collect()
        });
        for r in results {
            r?;
            count += 1;
        }
    }

    Ok(count)
}

#[derive(Debug, Serialize)]
pub struct SpriteSheetAtlas {
    pub image: String,
    pub frame_width: u32,
    pub frame_height: u32,
    pub sheet_width: u32,
    pub sheet_height: u32,
    pub columns: u32,
    pub rows: u32,
    pub fps: f32,
    pub frames: Vec<SpriteSheetFrameRect>,
}

#[derive(Debug, Serialize)]
pub struct SpriteSheetFrameRect {
    pub frame: i32,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Export all timeline frames packed into a grid Sprite Sheet `.png` plus companion `.atlas.json`.
pub fn export_sprite_sheet(
    project: &GpProject,
    camera: &ViewportCamera,
    png_path: &Path,
    opts: &AnimationExportOptions,
    columns: Option<u32>,
) -> Result<(usize, PathBuf), String> {
    let total = opts.frame_count() as u32;
    let cols = columns
        .filter(|&c| c >= 1)
        .unwrap_or_else(|| (total as f32).sqrt().ceil() as u32)
        .clamp(1, total.max(1));
    let rows = (total + cols - 1) / cols;

    let fw = opts.width.clamp(16, 1024);
    let fh = opts.height.clamp(16, 1024);
    let sw = fw * cols;
    let sh = fh * rows;

    if sw > 16384 || sh > 16384 {
        return Err(format!(
            "Sprite sheet dimensions {sw}x{sh} exceed 16384px limit; reduce frame resolution or range."
        ));
    }

    if let Some(parent) = png_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }

    let proj = prepare_project_for_export(project, opts.transparent_bg);
    let mut sheet = vec![0u8; (sw as usize) * (sh as usize) * 4];
    let mut frame_rects = Vec::with_capacity(total as usize);

    for (idx, f) in (opts.frame_start..=opts.frame_end).enumerate() {
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let ox = col * fw;
        let oy = row * fh;
        let frame_rgba = render_scene_rgba(&proj, camera, f, fw, fh, opts.show_grid);

        for y in 0..fh {
            let src_row = (y as usize) * (fw as usize) * 4;
            let dst_row = (((oy + y) as usize) * (sw as usize) + (ox as usize)) * 4;
            sheet[dst_row..dst_row + (fw as usize) * 4]
                .copy_from_slice(&frame_rgba[src_row..src_row + (fw as usize) * 4]);
        }

        frame_rects.push(SpriteSheetFrameRect {
            frame: f,
            x: ox,
            y: oy,
            w: fw,
            h: fh,
        });
    }

    let png_bytes = encode_png(&sheet, sw, sh).map_err(|e| format!("Sprite sheet PNG encode failed: {e}"))?;
    std::fs::write(png_path, png_bytes).map_err(|e| e.to_string())?;

    let atlas_path = png_path.with_extension("atlas.json");
    let atlas = SpriteSheetAtlas {
        image: png_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("spritesheet.png")
            .to_string(),
        frame_width: fw,
        frame_height: fh,
        sheet_width: sw,
        sheet_height: sh,
        columns: cols,
        rows,
        fps: opts.fps,
        frames: frame_rects,
    };
    let atlas_json = serde_json::to_string_pretty(&atlas).map_err(|e| e.to_string())?;
    std::fs::write(&atlas_path, atlas_json).map_err(|e| e.to_string())?;

    Ok((total as usize, atlas_path))
}
