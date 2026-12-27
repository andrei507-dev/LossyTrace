//! Картинка для сохранения: рисуется отдельно от окна, поэтому её размер от окна не зависит.
use crate::analysis::{Report, Spectrogram};
use crate::app::{facts, setup_fonts, verdict_color};
use crate::lang::Lang;
use crate::plot::Plot;
use eframe::egui::{self, pos2, vec2, Color32, Rect, RichText};
use eframe::egui_glow::Painter;
use eframe::glow::{self, HasContext as _};
use std::path::Path;
use std::sync::Arc;

/// Пропорции 3:2; в пикселях 1800×1200.
const SIZE: egui::Vec2 = vec2(1200.0, 800.0);
const SCALE: f32 = 1.5;

pub fn save(gl: &Arc<glow::Context>, out: &Path, l: Lang, name: &str, rep: &Report, spec: &Spectrogram) -> Result<(), String> {
    let ctx = egui::Context::default();
    setup_fonts(&ctx);
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_pixels_per_point(SCALE);
    let mut plot = None;
    let input = || {
        let mut i = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), SIZE)), max_texture_side: Some(4096), ..Default::default() };
        i.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.0);
        i
    };
    let mut draw = |ctx: &egui::Context| {
        let plot = plot.get_or_insert_with(|| Plot::new(ctx, spec.clone()));
        let frame = egui::Frame::new().fill(Color32::from_gray(24)).inner_margin(20.0);
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            ui.add(egui::Label::new(RichText::new(name).strong().size(22.0)).truncate());
            ui.horizontal(|ui| {
                ui.label(RichText::new(l.verdict(rep.verdict)).size(16.0).strong().color(verdict_color(rep.verdict, true)));
                ui.label(RichText::new(l.reason(rep)).size(16.0));
            });
            ui.weak(facts(l, rep));
            ui.add_space(6.0);
            plot.show(ui, l, rep.cutoff);
        });
    };
    // первый проход загружает шрифты и масштаб, второй рисует начисто
    let mut textures = ctx.run(input(), &mut draw).textures_delta;
    let full = ctx.run(input(), &mut draw);
    textures.append(full.textures_delta);
    let shapes = ctx.tessellate(full.shapes, full.pixels_per_point);
    let (w, h) = ((SIZE.x * SCALE) as u32, (SIZE.y * SCALE) as u32);
    let px = render(gl, w, h, |p| p.paint_and_update_textures([w, h], full.pixels_per_point, &shapes, &textures))?;
    // в OpenGL строки идут снизу вверх
    let rgb: Vec<u8> = px.chunks_exact(w as usize * 4).rev().flat_map(|r| r.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]])).collect();
    image::save_buffer(out, &rgb, w, h, image::ColorType::Rgb8).map_err(|e| e.to_string())
}

/// Рисует в память видеокарты, мимо окна, и возвращает точки RGBA.
fn render(gl: &Arc<glow::Context>, w: u32, h: u32, paint: impl FnOnce(&mut Painter)) -> Result<Vec<u8>, String> {
    let mut painter = Painter::new(gl.clone(), "", None, false).map_err(|e| e.to_string())?;
    let mut px = vec![0u8; (w * h * 4) as usize];
    // SAFETY: контекст OpenGL активен во время update(), созданные объекты здесь же и удаляются
    let ok = unsafe {
        let before = gl.get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING);
        let fbo = gl.create_framebuffer()?;
        let rb = gl.create_renderbuffer()?;
        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(rb));
        gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, w as i32, h as i32);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(rb));
        let ok = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
        if ok {
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            paint(&mut painter);
            gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
        }
        gl.bind_framebuffer(glow::FRAMEBUFFER, before);
        gl.bind_renderbuffer(glow::RENDERBUFFER, None);
        gl.delete_framebuffer(fbo);
        gl.delete_renderbuffer(rb);
        ok
    };
    painter.destroy();
    if ok { Ok(px) } else { Err("framebuffer".into()) }
}
