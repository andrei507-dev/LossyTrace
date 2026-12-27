//! Рисование спектрограммы со шкалами.
use crate::analysis::Spectrogram;
use crate::lang::{time, Lang};
use eframe::egui::{self, pos2, vec2, Align2, Color32, ColorImage, FontId, Pos2, Rect, Sense, Shape, Stroke, TextureHandle};

const DB_MIN: f32 = -120.0;
const DB_MAX: f32 = -20.0;

pub struct Plot {
    pub spec: Spectrogram,
    tex: TextureHandle,
    legend: TextureHandle,
    /// средний уровень по каждой полосе, дБ
    mean: Vec<f32>,
}

fn color(t: f32) -> Color32 {
    const S: [(f32, [f32; 3]); 7] = [
        (0.00, [4.0, 5.0, 14.0]),
        (0.20, [38.0, 20.0, 82.0]),
        (0.40, [120.0, 28.0, 109.0]),
        (0.58, [203.0, 65.0, 73.0]),
        (0.75, [246.0, 130.0, 30.0]),
        (0.90, [251.0, 203.0, 60.0]),
        (1.00, [252.0, 253.0, 200.0]),
    ];
    let t = t.clamp(0.0, 1.0);
    let k = S.windows(2).position(|w| t <= w[1].0).unwrap_or(S.len() - 2);
    let u = (t - S[k].0) / (S[k + 1].0 - S[k].0);
    let c = |i: usize| (S[k].1[i] + (S[k + 1].1[i] - S[k].1[i]) * u) as u8;
    Color32::from_rgb(c(0), c(1), c(2))
}

fn level(db: f32) -> f32 {
    (db - DB_MIN) / (DB_MAX - DB_MIN)
}

/// «Круглый» шаг шкалы, чтобы подписи не слипались.
fn step(range: f64, px: f32, min_px: f32, nice: &[f64]) -> f64 {
    let raw = range * min_px as f64 / px.max(1.0) as f64;
    nice.iter().copied().find(|s| *s >= raw).unwrap_or(raw)
}

impl Plot {
    pub fn new(ctx: &egui::Context, spec: Spectrogram) -> Self {
        let lut: Vec<Color32> = (0..256).map(|i| color(i as f32 / 255.0)).collect();
        let (w, h) = (spec.cols, spec.bins);
        let mut img = ColorImage::new([w, h], Color32::BLACK);
        for y in 0..h {
            let b = h - 1 - y;
            for x in 0..w {
                let v = level(spec.db[x * h + b]);
                img.pixels[y * w + x] = lut[(v.clamp(0.0, 1.0) * 255.0) as usize];
            }
        }
        let opt = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
        let mut mean = vec![0f32; h];
        for col in spec.db.chunks_exact(h) {
            mean.iter_mut().zip(col).for_each(|(m, d)| *m += d.max(-160.0));
        }
        mean.iter_mut().for_each(|m| *m /= w as f32);
        let mut lg = ColorImage::new([1, 256], Color32::BLACK);
        lg.pixels.iter_mut().zip(lut.iter().rev()).for_each(|(p, c)| *p = *c);
        Self {
            tex: ctx.load_texture("spectrogram", img, opt),
            legend: ctx.load_texture("legend", lg, egui::TextureOptions::LINEAR),
            mean,
            spec,
        }
    }

    pub fn show(&self, ui: &mut egui::Ui, l: Lang, cutoff: Option<f32>) {
        let (full, resp) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        if full.width() < 260.0 || full.height() < 90.0 {
            return;
        }
        let p = ui.painter_at(full);
        let text = ui.visuals().text_color();
        let weak = ui.visuals().weak_text_color();
        let font = FontId::proportional(12.0);
        let area = Rect::from_min_max(full.min + vec2(52.0, 20.0), full.max - vec2(62.0, 22.0));
        let side_w = (area.width() * 0.2).clamp(80.0, 190.0);
        let main = Rect::from_min_max(area.min, pos2(area.right() - side_w - 10.0, area.bottom()));
        let side = Rect::from_min_max(pos2(main.right() + 10.0, area.top()), area.max);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.image(self.tex.id(), main, uv, Color32::WHITE);
        p.rect_filled(side, 0.0, color(0.0));

        let ny = self.spec.nyquist;
        let y_of = |hz: f32| area.bottom() - hz / ny * area.height();
        // частоты
        let st = step(ny as f64, area.height(), 24.0, &[1000.0, 2000.0, 4000.0, 5000.0, 10000.0, 20000.0]) as f32;
        p.text(full.left_top() + vec2(46.0, 2.0), Align2::RIGHT_TOP, l.s("кГц", "kHz"), font.clone(), weak);
        let mut f = 0.0;
        while f <= ny {
            let y = y_of(f);
            p.line_segment([pos2(main.left() - 4.0, y), pos2(main.left(), y)], Stroke::new(1.0_f32, weak));
            p.text(pos2(main.left() - 7.0, y), Align2::RIGHT_CENTER, format!("{}", (f / 1000.0) as i32), font.clone(), text);
            p.line_segment([pos2(side.left(), y), pos2(side.right(), y)], Stroke::new(1.0_f32, Color32::from_white_alpha(18)));
            f += st;
        }
        // время
        let nice = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0, 7200.0];
        let st = step(self.spec.seconds, main.width(), 64.0, &nice);
        let mut t = 0.0;
        while t <= self.spec.seconds {
            let x = main.left() + (t / self.spec.seconds) as f32 * main.width();
            p.line_segment([pos2(x, main.bottom()), pos2(x, main.bottom() + 4.0)], Stroke::new(1.0_f32, weak));
            if x < main.right() - 14.0 || t == 0.0 {
                p.text(pos2(x, main.bottom() + 5.0), Align2::CENTER_TOP, time(t), font.clone(), text);
            }
            t += st;
        }
        // средний спектр
        let x_of = |db: f32| side.left() + level(db).clamp(0.0, 1.0) * side.width();
        let n = self.mean.len();
        let pts: Vec<Pos2> = (0..n).map(|i| pos2(x_of(self.mean[i]), y_of((i as f32 + 0.5) / n as f32 * ny))).collect();
        p.add(Shape::line(pts, Stroke::new(1.5_f32, Color32::from_rgb(250, 190, 90))));
        p.text(side.center_top() - vec2(0.0, 3.0), Align2::CENTER_BOTTOM, l.s("Средний уровень", "Average level"), font.clone(), weak);
        // шкала громкости
        let bar = Rect::from_min_max(pos2(area.right() + 12.0, area.top()), pos2(area.right() + 22.0, area.bottom()));
        p.image(self.legend.id(), bar, uv, Color32::WHITE);
        p.text(pos2(bar.left(), bar.top() - 3.0), Align2::LEFT_BOTTOM, l.s("дБ", "dB"), font.clone(), weak);
        for db in [-20, -40, -60, -80, -100, -120] {
            let y = bar.bottom() - level(db as f32) * bar.height();
            p.text(pos2(bar.right() + 5.0, y), Align2::LEFT_CENTER, db.to_string().replace('-', "−"), font.clone(), text);
        }
        // линия среза
        if let Some(c) = cutoff {
            let y = y_of(c);
            let s = Stroke::new(1.5_f32, Color32::from_rgb(90, 230, 255));
            p.extend(Shape::dashed_line(&[pos2(main.left(), y), pos2(area.right(), y)], s, 6.0, 5.0));
            self.tag(&p, pos2(main.right() - 6.0, y - 4.0), Align2::RIGHT_BOTTOM, format!("{} {}", l.s("срез", "cutoff"), l.khz(c)), s.color);
        }
        // показания под курсором
        if let Some(m) = resp.hover_pos().filter(|m| main.contains(*m)) {
            let hz = (area.bottom() - m.y) / area.height() * ny;
            let u = (m.x - main.left()) / main.width();
            let c = ((u * self.spec.cols as f32) as usize).min(self.spec.cols - 1);
            let b = ((hz / ny * n as f32) as usize).min(n - 1);
            let db = self.spec.db[c * n + b].max(-160.0);
            let s = Stroke::new(1.0_f32, Color32::from_white_alpha(90));
            p.line_segment([pos2(main.left(), m.y), pos2(area.right(), m.y)], s);
            p.line_segment([pos2(m.x, main.top()), pos2(m.x, main.bottom())], s);
            let label = format!("{}   {}   {:.0} {}", time(u as f64 * self.spec.seconds), l.khz(hz), db, l.s("дБ", "dB")).replace('-', "−");
            let left = m.x > main.center().x;
            let top = m.y < main.top() + 30.0;
            let a = match (left, top) {
                (true, true) => Align2::RIGHT_TOP,
                (true, false) => Align2::RIGHT_BOTTOM,
                (false, true) => Align2::LEFT_TOP,
                (false, false) => Align2::LEFT_BOTTOM,
            };
            let off = vec2(if left { -10.0 } else { 10.0 }, if top { 10.0 } else { -10.0 });
            self.tag(&p, m + off, a, label, Color32::WHITE);
        }
    }

    fn tag(&self, p: &egui::Painter, at: Pos2, a: Align2, s: String, c: Color32) {
        let g = p.layout_no_wrap(s, FontId::proportional(12.5), c);
        let r = a.anchor_size(at, g.size());
        p.rect_filled(r.expand2(vec2(5.0, 2.0)), 3.0, Color32::from_black_alpha(190));
        p.galley(r.min, g, c);
    }
}
