//! Окно программы.
use crate::analysis::{Fail, Report, Verdict};
use crate::help;
use crate::lang::{time, Lang};
use crate::picture;
use crate::plot::Plot;
use crate::report;
use crate::scan::{self, Msg, Queue, Stop};
use eframe::egui::{self, Align, Color32, Key, Layout, RichText};
use egui_extras::{Column, TableBuilder};
use std::cmp::Ordering as Ord_;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

struct Row {
    path: PathBuf,
    name: String,
    res: Option<Result<Report, Fail>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Verdict,
    Name,
    Format,
    Rate,
    Kbps,
    Length,
    Cutoff,
}

enum View {
    None,
    Loading,
    Ready(Box<Plot>),
    Failed(Fail),
}

pub struct App {
    lang: Lang,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    queue: Queue,
    stop: Stop,
    /// номер «поколения» списка: сообщения от очищенного списка игнорируются
    batch: u64,
    scans: usize,
    rows: Vec<Row>,
    base: u64,
    known: HashSet<PathBuf>,
    done: usize,
    started: Option<Instant>,
    took: Duration,
    order: Vec<usize>,
    dirty: bool,
    sorted_at: Instant,
    sort: Sort,
    desc: bool,
    only_bad: bool,
    find: String,
    selected: Option<usize>,
    scroll: bool,
    view: View,
    view_id: u64,
    view_stop: Stop,
    save_png: Option<PathBuf>,
    note: Option<(String, Instant)>,
    help: bool,
}

pub fn setup_fonts(ctx: &egui::Context) {
    // Системный шрифт; если его нет, остаётся встроенный (кириллица в нём есть).
    let file = if cfg!(target_os = "macos") {
        "/System/Library/Fonts/Supplemental/Arial.ttf".into()
    } else {
        std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into()).join("Fonts").join("segoeui.ttf")
    };
    let mut fonts = egui::FontDefinitions::default();
    let list = fonts.families.entry(egui::FontFamily::Proportional).or_default();
    if let Ok(b) = std::fs::read(file) {
        fonts.font_data.insert("system".into(), std::sync::Arc::new(egui::FontData::from_owned(b)));
        list.insert(0, "system".into());
        ctx.set_fonts(fonts);
    }
    ctx.style_mut_of(egui::Theme::Dark, |s| s.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_gray(208));
    ctx.style_mut_of(egui::Theme::Light, |s| s.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_gray(35));
    ctx.all_styles_mut(|s| {
        s.interaction.selectable_labels = false;
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        for (k, size) in [(egui::TextStyle::Body, 14.0), (egui::TextStyle::Button, 14.0), (egui::TextStyle::Small, 12.0)] {
            s.text_styles.insert(k, egui::FontId::proportional(size));
        }
    });
}

pub fn verdict_color(v: Verdict, dark: bool) -> Color32 {
    let (d, l) = match v {
        Verdict::Fake => ((255, 110, 100), (196, 38, 30)),
        Verdict::Doubt => ((245, 185, 70), (160, 95, 0)),
        Verdict::Unclear => ((165, 170, 185), (100, 104, 116)),
        Verdict::Good => ((95, 205, 130), (20, 125, 60)),
        Verdict::Lossy => ((120, 175, 240), (30, 95, 175)),
    };
    let c = if dark { d } else { l };
    Color32::from_rgb(c.0, c.1, c.2)
}

fn open_external(path: &Path, reveal: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("explorer.exe");
        if reveal {
            c.raw_arg(format!("/select,\"{}\"", path.display()));
        } else {
            c.raw_arg(format!("\"{}\"", path.display()));
        }
        let _ = c.spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let mut c = std::process::Command::new("open");
        if reveal {
            c.arg("-R");
        }
        let _ = c.arg(path).spawn();
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let p = if reveal { path.parent().unwrap_or(path) } else { path };
        let _ = std::process::Command::new("xdg-open").arg(p).spawn();
    }
}

/// Технические данные файла одной строкой.
pub fn facts(l: Lang, r: &Report) -> String {
    let mut s = format!("{} · {}", r.info.codec, l.khz(r.info.rate as f32));
    if let Some(b) = r.info.bits {
        s += &format!(" · {b} {}", l.s("бит", "bit"));
    }
    s += &format!(" · {} {} · {}", r.info.kbps, l.s("кбит/с", "kbps"), time(r.info.seconds));
    if r.cutoff.is_some() {
        s += &format!(" · {} {:.0} {}", l.s("обрыв", "drop"), r.drop_db, l.s("дБ", "dB"));
    }
    if r.info.bad_packets > 0 {
        s += &format!(" · {}: {}", l.s("повреждённых блоков", "damaged blocks"), r.info.bad_packets);
    }
    s
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, args: Vec<PathBuf>) -> Self {
        setup_fonts(&cc.egui_ctx);
        let lang = match cc.storage.and_then(|s| s.get_string("lang")).as_deref() {
            Some("ru") => Lang::Ru,
            Some("en") => Lang::En,
            _ => Lang::system(),
        };
        let (tx, rx) = channel();
        let queue = Queue::default();
        let ctx = cc.egui_ctx.clone();
        scan::start_workers(&queue, &tx, move || ctx.request_repaint_after(Duration::from_millis(60)));
        let mut app = Self {
            lang,
            tx,
            rx,
            queue,
            stop: Stop::default(),
            batch: 0,
            scans: 0,
            rows: Vec::new(),
            base: 0,
            known: HashSet::new(),
            done: 0,
            started: None,
            took: Duration::ZERO,
            order: Vec::new(),
            dirty: false,
            sorted_at: Instant::now(),
            sort: Sort::Verdict,
            desc: false,
            only_bad: false,
            find: String::new(),
            selected: None,
            scroll: false,
            view: View::None,
            view_id: 0,
            view_stop: Stop::default(),
            save_png: None,
            note: None,
            help: false,
        };
        if !args.is_empty() {
            app.add(&cc.egui_ctx, args);
        }
        app
    }

    fn add(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if self.started.is_none() {
            self.started = Some(Instant::now());
        }
        self.scans += 1;
        let (tx, ctx, stop, batch) = (self.tx.clone(), ctx.clone(), self.stop.clone(), self.batch);
        std::thread::spawn(move || {
            scan::expand(paths, &stop, |b| {
                let _ = tx.send(Msg::Found(batch, b));
                ctx.request_repaint();
            });
            let _ = tx.send(Msg::ScanDone(batch));
            ctx.request_repaint();
        });
    }

    fn halt(&mut self) {
        self.queue.clear();
        self.stop.store(true, Ordering::Relaxed);
        self.stop = Stop::default();
        self.batch += 1;
        self.scans = 0;
    }

    /// Остановить: непроверенные файлы убираем из списка.
    fn stop_all(&mut self) {
        self.halt();
        let keep = self.selected.map(|i| self.rows[i].path.clone());
        self.base += self.rows.len() as u64;
        self.rows.retain(|r| r.res.is_some());
        self.known = self.rows.iter().map(|r| r.path.clone()).collect();
        self.done = self.rows.len();
        self.selected = keep.and_then(|p| self.rows.iter().position(|r| r.path == p));
        self.finish_clock();
        self.dirty = true;
        self.order.clear();
    }

    fn clear(&mut self) {
        self.halt();
        self.base += self.rows.len() as u64;
        self.rows.clear();
        self.known.clear();
        self.order.clear();
        self.done = 0;
        self.started = None;
        self.took = Duration::ZERO;
        self.close_view();
    }

    fn finish_clock(&mut self) {
        if let Some(t) = self.started.take() {
            self.took += t.elapsed();
        }
    }

    fn busy(&self) -> bool {
        self.scans > 0 || self.done < self.rows.len()
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Found(b, paths) if b == self.batch => {
                    let mut jobs = Vec::new();
                    for p in paths {
                        if !self.known.insert(p.clone()) {
                            continue;
                        }
                        jobs.push((self.base + self.rows.len() as u64, p.clone(), self.stop.clone()));
                        let name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                        self.rows.push(Row { path: p, name, res: None });
                    }
                    self.queue.push(jobs);
                    self.dirty = true;
                }
                Msg::ScanDone(b) if b == self.batch => {
                    self.scans = self.scans.saturating_sub(1);
                    if self.rows.is_empty() && self.scans == 0 {
                        self.say(self.lang.s("Звуковых файлов не найдено", "No audio files found").into());
                    }
                    if self.rows.len() == 1 && self.selected.is_none() {
                        self.select(ctx, 0);
                    }
                }
                Msg::Done(id, r) => {
                    if let Some(row) = id.checked_sub(self.base).and_then(|i| self.rows.get_mut(i as usize)) {
                        if row.res.is_none() {
                            self.done += 1;
                        }
                        row.res = Some(r);
                        self.dirty = true;
                    }
                }
                Msg::Spectrum(id, r) if id == self.view_id => {
                    self.view = match r {
                        Ok(s) => View::Ready(Box::new(Plot::new(ctx, s))),
                        Err(e) => View::Failed(e),
                    };
                }
                _ => {}
            }
        }
        if !self.busy() {
            self.finish_clock();
        }
    }

    fn select(&mut self, ctx: &egui::Context, i: usize) {
        if self.selected == Some(i) {
            return;
        }
        self.selected = Some(i);
        self.view_stop.store(true, Ordering::Relaxed);
        self.view_stop = Stop::default();
        self.view_id += 1;
        self.view = View::Loading;
        let (id, stop, tx, ctx, path) =
            (self.view_id, self.view_stop.clone(), self.tx.clone(), ctx.clone(), self.rows[i].path.clone());
        std::thread::spawn(move || {
            // при быстром пролистывании стрелками не начинаем лишнюю работу
            std::thread::sleep(Duration::from_millis(60));
            let r = crate::analysis::spectrogram(&path, &stop);
            let _ = tx.send(Msg::Spectrum(id, r));
            ctx.request_repaint();
        });
    }

    fn open_help(&mut self, ctx: &egui::Context) {
        if self.help {
            help::focus(ctx);
        }
        self.help = true;
    }

    fn say(&mut self, s: String) {
        self.note = Some((s, Instant::now()));
    }

    fn resort(&mut self) {
        // во время проверки пересортировываем не чаще трёх раз в секунду
        if !self.dirty || (self.busy() && self.sorted_at.elapsed() < Duration::from_millis(330)) {
            return;
        }
        let find = self.find.to_lowercase();
        let ok = |r: &Row| r.res.as_ref().and_then(|x| x.as_ref().ok()).cloned();
        let info: HashMap<usize, Report> = self.rows.iter().enumerate().filter_map(|(i, r)| ok(r).map(|x| (i, x))).collect();
        let mut v: Vec<usize> = (0..self.rows.len())
            .filter(|&i| !self.only_bad || info.get(&i).is_some_and(|r| r.verdict <= Verdict::Doubt))
            .filter(|&i| find.is_empty() || self.rows[i].path.to_string_lossy().to_lowercase().contains(&find))
            .collect();
        let rank = |i: usize| match &self.rows[i].res {
            Some(Ok(r)) => r.verdict as u8,
            Some(Err(_)) => 8,
            None => 9,
        };
        let (sort, desc) = (self.sort, self.desc);
        v.sort_by(|&a, &b| {
            let by = |f: &dyn Fn(&Report) -> f64| match (info.get(&a), info.get(&b)) {
                (Some(x), Some(y)) => {
                    let o = f(x).total_cmp(&f(y));
                    if desc { o.reverse() } else { o }
                }
                (Some(_), None) => Ord_::Less,
                (None, Some(_)) => Ord_::Greater,
                _ => Ord_::Equal,
            };
            let flip = |o: Ord_| if desc { o.reverse() } else { o };
            let o = match sort {
                Sort::Verdict => flip(rank(a).cmp(&rank(b))),
                Sort::Name => flip(self.rows[a].name.to_lowercase().cmp(&self.rows[b].name.to_lowercase())),
                Sort::Format => match (info.get(&a), info.get(&b)) {
                    (Some(x), Some(y)) => flip(x.info.codec.cmp(&y.info.codec)),
                    _ => by(&|_| 0.0),
                },
                Sort::Rate => by(&|r| r.info.rate as f64),
                Sort::Kbps => by(&|r| r.info.kbps as f64),
                Sort::Length => by(&|r| r.info.seconds),
                Sort::Cutoff => by(&|r| r.cutoff.unwrap_or(1e9) as f64),
            };
            o.then_with(|| self.rows[a].path.cmp(&self.rows[b].path))
        });
        self.order = v;
        self.dirty = false;
        self.sorted_at = Instant::now();
    }

    fn toolbar(&mut self, ctx: &egui::Context) {
        let l = self.lang;
        // в узком окне поиск и галочка не помещаются рядом с кнопками
        let wide = ctx.screen_rect().width() >= 1060.0;
        egui::TopBottomPanel::top("bar").frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(8.0)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button(l.s("Открыть папку…", "Open folder…")).clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        self.add(ctx, vec![p]);
                    }
                }
                if ui.button(l.s("Открыть файлы…", "Open files…")).clicked() {
                    let d = rfd::FileDialog::new().add_filter(l.s("Звук", "Audio"), crate::analysis::EXTENSIONS);
                    if let Some(p) = d.pick_files() {
                        self.add(ctx, p);
                    }
                }
                if self.busy() {
                    if ui.button(l.s("Остановить", "Stop")).clicked() {
                        self.stop_all();
                    }
                } else {
                    let some = !self.rows.is_empty();
                    if ui.add_enabled(some, egui::Button::new(l.s("Очистить", "Clear"))).clicked() {
                        self.clear();
                    }
                    let b = egui::Button::new(l.s("Сохранить таблицу…", "Save table…"));
                    if ui.add_enabled(some, b).clicked() {
                        self.save_table();
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for (v, t) in [(Lang::En, "EN"), (Lang::Ru, "RU")] {
                        if ui.selectable_label(l == v, t).clicked() {
                            self.lang = v;
                        }
                    }
                    if ui.button(l.s("Справка", "Help")).on_hover_text(if cfg!(target_os = "macos") { "Fn+F1" } else { "F1" }).clicked() {
                        self.open_help(ctx);
                    }
                    if wide {
                        ui.separator();
                        self.filters(ui);
                    }
                });
            });
            if !wide {
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| self.filters(ui));
            }
        });
    }

    fn filters(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        let e = egui::TextEdit::singleline(&mut self.find).hint_text(l.s("Поиск", "Search")).desired_width(150.0);
        if ui.add(e).changed() {
            self.dirty = true;
        }
        if ui.checkbox(&mut self.only_bad, l.s("Только подозрительные", "Suspicious only")).changed() {
            self.dirty = true;
        }
    }

    fn save_table(&mut self) {
        let l = self.lang;
        let d = rfd::FileDialog::new().add_filter("CSV", &["csv"]).set_file_name("LossyTrace.csv");
        if let Some(p) = d.save_file() {
            let it = self.order.iter().filter_map(|&i| self.rows[i].res.as_ref().map(|r| (self.rows[i].path.as_path(), r)));
            let ok = std::fs::write(&p, report::csv(l, it)).is_ok();
            self.say(if ok {
                l.s("Таблица сохранена", "Table saved").into()
            } else {
                l.s("Не удалось сохранить: файл открыт в другой программе?", "Could not save: is the file open elsewhere?").into()
            });
        }
    }

    fn status(&mut self, ctx: &egui::Context) {
        let l = self.lang;
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some((s, t)) = &self.note {
                    if t.elapsed() < Duration::from_secs(5) {
                        ui.label(RichText::new(s).strong());
                        ctx.request_repaint_after(Duration::from_millis(500));
                        ui.separator();
                    }
                }
                let n = self.rows.len();
                if n == 0 {
                    ui.weak(if self.scans > 0 { l.s("Ищу файлы…", "Looking for files…") } else { l.s("Готово к работе", "Ready") });
                    return;
                }
                let sec = (self.took + self.started.map_or(Duration::ZERO, |t| t.elapsed())).as_secs_f64();
                if self.busy() {
                    ui.add(egui::ProgressBar::new(self.done as f32 / n as f32).desired_width(220.0));
                    ctx.request_repaint_after(Duration::from_millis(200));
                }
                ui.label(format!("{} {} {} {}", l.s("Проверено", "Checked"), self.done, l.s("из", "of"), n));
                ui.weak(format!("{} {}", l.num(sec, 1), l.s("с", "s")));
                ui.separator();
                let mut c = [0usize; 6];
                for r in &self.rows {
                    match &r.res {
                        Some(Ok(r)) => c[r.verdict as usize] += 1,
                        Some(Err(_)) => c[5] += 1,
                        None => {}
                    }
                }
                let dark = ui.visuals().dark_mode;
                for v in [Verdict::Fake, Verdict::Doubt, Verdict::Unclear, Verdict::Good, Verdict::Lossy] {
                    if c[v as usize] > 0 {
                        ui.label(RichText::new(format!("{}: {}", l.verdict(v), c[v as usize])).color(verdict_color(v, dark)));
                    }
                }
                if c[5] > 0 {
                    ui.label(format!("{}: {}", l.s("Ошибки", "Errors"), c[5]));
                }
            });
        });
    }

    fn details(&mut self, ctx: &egui::Context) {
        let Some(i) = self.selected else { return };
        let l = self.lang;
        let h = ctx.screen_rect().height();
        egui::TopBottomPanel::bottom("details").resizable(true).default_height(h * 0.5).height_range(180.0..=h * 0.75).show(ctx, |ui| {
            ui.add_space(4.0);
            let row = &self.rows[i];
            let mut cutoff = None;
            let mut save = false;
            let mut close = false;
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    close = ui.button(l.s("К списку", "Back to list")).on_hover_text("Esc").clicked();
                    let ready = matches!(self.view, View::Ready(_)) && matches!(row.res, Some(Ok(_)));
                    save = ui.add_enabled(ready, egui::Button::new(l.s("Сохранить картинку…", "Save image…"))).clicked();
                    if ui.button(l.s("Показать в папке", "Show in folder")).clicked() {
                        open_external(&row.path, true);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(&row.name).strong().size(16.0)).truncate());
                    });
                });
            });
            match &row.res {
                Some(Ok(r)) => {
                    cutoff = r.cutoff;
                    let dark = ui.visuals().dark_mode;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(l.verdict(r.verdict)).strong().color(verdict_color(r.verdict, dark)));
                        ui.label(l.reason(r));
                        ui.weak(facts(l, r));
                    });
                }
                Some(Err(e)) => {
                    ui.label(l.fail(*e));
                }
                None => {
                    ui.weak(l.s("В очереди на проверку…", "Waiting to be checked…"));
                }
            }
            match &self.view {
                View::Ready(p) => p.show(ui, l, cutoff),
                View::Loading => {
                    ui.centered_and_justified(|ui| ui.spinner());
                }
                View::Failed(e) => {
                    ui.centered_and_justified(|ui| ui.weak(l.fail(*e)));
                }
                View::None => {}
            }
            if save {
                let name = Path::new(&row.name).file_stem().map_or("spectrum".into(), |s| s.to_string_lossy().into_owned());
                let d = rfd::FileDialog::new().add_filter("PNG", &["png"]).set_file_name(format!("{name}.png"));
                if let Some(p) = d.save_file() {
                    self.save_png = Some(p);
                    ctx.request_repaint();
                }
            }
            if close {
                self.close_view();
            }
        });
    }

    fn save_picture(&mut self, frame: &eframe::Frame) {
        let Some(path) = self.save_png.take() else { return };
        let l = self.lang;
        let row = self.selected.map(|i| &self.rows[i]);
        let ok = match (frame.gl(), row, &self.view) {
            (Some(gl), Some(Row { name, res: Some(Ok(r)), .. }), View::Ready(p)) => {
                picture::save(gl, &path, l, name, r, &p.spec).is_ok()
            }
            _ => false,
        };
        self.say(if ok { l.s("Картинка сохранена", "Image saved") } else { l.s("Не удалось сохранить картинку", "Could not save the image") }.into());
    }

    /// Убрать спектрограмму, чтобы список снова занял всё окно.
    fn close_view(&mut self) {
        self.selected = None;
        self.view_stop.store(true, Ordering::Relaxed);
        self.view_id += 1;
        self.view = View::None;
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if self.order.is_empty() || ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        if self.selected.is_some() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.close_view();
        }
        let d = ctx.input(|i| i.num_presses(Key::ArrowDown) as i64 - i.num_presses(Key::ArrowUp) as i64);
        if d != 0 {
            let cur = self.selected.and_then(|s| self.order.iter().position(|&x| x == s));
            let next = cur.map_or(0, |c| (c as i64 + d).clamp(0, self.order.len() as i64 - 1) as usize);
            self.select(ctx, self.order[next]);
            self.scroll = true;
        }
    }

    fn table(&mut self, ctx: &egui::Context) {
        let l = self.lang;
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.rows.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() * 0.36);
                    ui.label(RichText::new(l.s("Перетащите сюда папку с музыкой или файлы", "Drop a music folder or files here")).size(22.0));
                    ui.add_space(6.0);
                    ui.weak(l.s(
                        "Программа найдёт срез высоких частот и покажет, какие файлы похожи на перекодированные",
                        "The program finds the treble cutoff and shows which files look transcoded",
                    ));
                    ui.weak("FLAC · WAV · AIFF · ALAC · MP3 · AAC · OGG · Opus");
                });
                return;
            }
            if self.order.is_empty() && !self.dirty {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.weak(l.s("Подходящих файлов нет", "No matching files"));
                });
                return;
            }
            let dark = ui.visuals().dark_mode;
            let mut click = None;
            let mut sort = None;
            let mut tb = TableBuilder::new(ui)
                .striped(true)
                .sense(egui::Sense::click())
                .cell_layout(Layout::left_to_right(Align::Center))
                .auto_shrink(false)
                .column(Column::initial(130.0).at_least(110.0).resizable(true).clip(true))
                .column(Column::initial(290.0).at_least(120.0).resizable(true).clip(true))
                .column(Column::initial(66.0).at_least(50.0))
                .column(Column::initial(70.0).at_least(56.0))
                .column(Column::initial(72.0).at_least(56.0))
                .column(Column::initial(64.0).at_least(50.0))
                .column(Column::initial(84.0).at_least(64.0))
                .column(Column::remainder().at_least(160.0).clip(true));
            if std::mem::take(&mut self.scroll) {
                if let Some(p) = self.selected.and_then(|s| self.order.iter().position(|&x| x == s)) {
                    tb = tb.scroll_to_row(p, None);
                }
            }
            tb.header(26.0, |mut h| {
                let cols = [
                    (l.s("Оценка", "Verdict"), Some(Sort::Verdict)),
                    (l.s("Файл", "File"), Some(Sort::Name)),
                    (l.s("Формат", "Format"), Some(Sort::Format)),
                    (l.s("кГц", "kHz"), Some(Sort::Rate)),
                    (l.s("кбит/с", "kbps"), Some(Sort::Kbps)),
                    (l.s("Время", "Length"), Some(Sort::Length)),
                    (l.s("Срез", "Cutoff"), Some(Sort::Cutoff)),
                    (l.s("Пояснение", "Details"), None),
                ];
                for (name, key) in cols {
                    let (_, r) = h.col(|ui| {
                        let mark = if key == Some(self.sort) { if self.desc { " ⏷" } else { " ⏶" } } else { "" };
                        ui.strong(format!("{name}{mark}"));
                    });
                    if r.clicked() {
                        sort = key;
                    }
                }
            })
            .body(|body| {
                body.rows(24.0, self.order.len(), |mut t| {
                    let i = self.order[t.index()];
                    let row = &self.rows[i];
                    t.set_selected(self.selected == Some(i));
                    let rep = row.res.as_ref().and_then(|r| r.as_ref().ok());
                    let (_, cell) = t.col(|ui| match &row.res {
                        Some(Ok(r)) => {
                            ui.label(RichText::new(l.verdict(r.verdict)).color(verdict_color(r.verdict, dark)));
                        }
                        Some(Err(_)) => {
                            ui.label(l.s("Ошибка", "Error"));
                        }
                        None => {
                            ui.weak("…");
                        }
                    });
                    if let Some(r) = rep {
                        cell.on_hover_text(l.verdict_hint(r.verdict));
                    }
                    let cell = |ui: &mut egui::Ui, s: String| {
                        ui.add(egui::Label::new(s).truncate());
                    };
                    t.col(|ui| cell(ui, row.name.clone()));
                    let get = |f: &dyn Fn(&Report) -> String| rep.map_or(String::new(), f);
                    t.col(|ui| cell(ui, get(&|r| r.info.codec.clone())));
                    t.col(|ui| cell(ui, get(&|r| l.num(r.info.rate as f64 / 1000.0, 1))));
                    t.col(|ui| cell(ui, get(&|r| r.info.kbps.to_string())));
                    t.col(|ui| cell(ui, get(&|r| time(r.info.seconds))));
                    t.col(|ui| cell(ui, get(&|r| r.cutoff.map_or("—".into(), |c| l.khz(c)))));
                    t.col(|ui| match &row.res {
                        Some(Ok(r)) => cell(ui, l.reason(r)),
                        Some(Err(e)) => cell(ui, l.fail(*e).into()),
                        None => {}
                    });
                    let resp = t.response();
                    if resp.clicked() || resp.secondary_clicked() {
                        click = Some(i);
                    }
                    if resp.double_clicked() {
                        open_external(&row.path, false);
                    }
                    resp.context_menu(|ui| {
                        if ui.button(l.s("Воспроизвести", "Play")).clicked() {
                            open_external(&row.path, false);
                            ui.close_menu();
                        }
                        if ui.button(l.s("Показать в папке", "Show in folder")).clicked() {
                            open_external(&row.path, true);
                            ui.close_menu();
                        }
                        if ui.button(l.s("Скопировать путь", "Copy path")).clicked() {
                            ui.ctx().copy_text(row.path.display().to_string());
                            ui.close_menu();
                        }
                    });
                });
            });
            if let Some(s) = sort {
                self.desc = self.sort == s && !self.desc;
                self.sort = s;
                self.dirty = true;
                self.sorted_at -= Duration::from_secs(1);
            }
            if let Some(i) = click {
                self.select(ctx, i);
            }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.receive(ctx);
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        self.add(ctx, dropped);
        self.save_picture(frame);
        self.resort();
        self.keys(ctx);
        self.toolbar(ctx);
        self.status(ctx);
        self.details(ctx);
        self.table(ctx);
        if ctx.input(|i| i.key_pressed(Key::F1)) {
            self.open_help(ctx);
        }
        if self.help {
            self.help = help::show(ctx, self.lang);
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop")));
            let r = ctx.screen_rect();
            p.rect_filled(r, 0.0, Color32::from_black_alpha(170));
            let s = self.lang.s("Отпустите, чтобы проверить", "Drop to check");
            p.text(r.center(), egui::Align2::CENTER_CENTER, s, egui::FontId::proportional(26.0), Color32::WHITE);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("lang", self.lang.s("ru", "en").into());
    }
}
