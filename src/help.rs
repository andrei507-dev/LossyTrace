//! Окно справки. Тексты лежат в help_ru.md и help_en.md и встроены в exe.
use crate::lang::Lang;
use eframe::egui::{self, text::LayoutJob, FontId, Key, RichText, TextFormat, ViewportBuilder, ViewportCommand, ViewportId};

pub fn text(l: Lang) -> &'static str {
    l.s(include_str!("help_ru.md"), include_str!("help_en.md"))
}

fn window_id() -> ViewportId {
    ViewportId::from_hash_of("help")
}

/// Поднять уже открытое окно поверх остальных.
pub fn focus(ctx: &egui::Context) {
    ctx.send_viewport_cmd_to(window_id(), ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd_to(window_id(), ViewportCommand::Focus);
}

/// Рисует отдельное окно. Возвращает false, когда его закрыли.
pub fn show(ctx: &egui::Context, l: Lang) -> bool {
    let builder = ViewportBuilder::default()
        .with_title(l.s("Справка — LossyTrace", "Help — LossyTrace"))
        .with_inner_size([720.0, 620.0])
        .with_min_inner_size([420.0, 300.0])
        .with_icon(crate::icon());
    ctx.show_viewport_immediate(window_id(), builder, |ctx, _| {
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 6)).show(ui, |ui| render(ui, text(l)));
            });
        });
        !ctx.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape))
    })
}

/// Простая разметка: `## `, `### `, `- `, `**жирный**`, строка-ссылка `https://…`, `{version}`. Одна строка — один абзац.
fn render(ui: &mut egui::Ui, md: &str) {
    for line in md.lines().map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(h) = line.strip_prefix("### ") {
            ui.add_space(8.0);
            ui.label(RichText::new(h).size(16.0).strong());
        } else if let Some(h) = line.strip_prefix("## ") {
            ui.add_space(14.0);
            ui.label(RichText::new(h).size(21.0).strong());
            ui.separator();
        } else if let Some(t) = line.strip_prefix("- ") {
            ui.horizontal_top(|ui| {
                ui.add_space(6.0);
                ui.label("•");
                ui.add(egui::Label::new(rich(ui, t)).wrap());
            });
        } else if line.starts_with("https://") {
            ui.hyperlink(line);
        } else {
            ui.add(egui::Label::new(rich(ui, &line.replace("{version}", env!("CARGO_PKG_VERSION")))).wrap());
        }
    }
    ui.add_space(12.0);
}

fn rich(ui: &egui::Ui, s: &str) -> LayoutJob {
    let v = ui.visuals();
    let mut job = LayoutJob::default();
    for (i, part) in s.split("**").enumerate() {
        let color = if i % 2 == 1 { v.strong_text_color() } else { v.text_color() };
        let format = TextFormat { font_id: FontId::proportional(14.5), color, line_height: Some(21.0), ..Default::default() };
        job.append(part, 0.0, format);
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::Verdict;

    fn shape(l: Lang) -> Vec<&'static str> {
        text(l).lines().filter(|s| !s.trim().is_empty()).map(|s| s.split(' ').next().unwrap()).map(|m| if ["##", "###", "-"].contains(&m) || m.starts_with("https://") { m } else { "p" }).collect()
    }

    #[test]
    fn both_languages_have_the_same_structure() {
        assert_eq!(shape(Lang::Ru), shape(Lang::En));
    }

    #[test]
    fn markup_is_closed_and_every_verdict_is_explained() {
        for l in [Lang::Ru, Lang::En] {
            for s in text(l).lines() {
                assert_eq!(s.matches("**").count() % 2, 0, "{s}");
            }
            for v in [Verdict::Fake, Verdict::Doubt, Verdict::Unclear, Verdict::Good, Verdict::Lossy] {
                assert!(text(l).lines().any(|s| s.trim() == format!("### {}", l.verdict(v))));
            }
        }
    }
}
