//! Таблица результатов в CSV, который сразу открывается в Excel.
use crate::analysis::{Fail, Report};
use crate::lang::{time, Lang};
use crate::scan::{self, Msg, Queue};
use std::path::{Path, PathBuf};
use std::sync::{atomic::AtomicBool, mpsc, Arc};

pub fn csv<'a>(l: Lang, rows: impl Iterator<Item = (&'a Path, &'a Result<Report, Fail>)>) -> String {
    let sep = l.s(";", ",");
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut o = String::from("\u{feff}");
    let head = [
        l.s("Оценка", "Verdict"),
        l.s("Пояснение", "Details"),
        l.s("Срез, кГц", "Cutoff, kHz"),
        l.s("Формат", "Format"),
        l.s("Частота, Гц", "Sample rate, Hz"),
        l.s("Бит", "Bits"),
        l.s("Битрейт, кбит/с", "Bitrate, kbps"),
        l.s("Длительность", "Length"),
        l.s("Повреждённых блоков", "Damaged blocks"),
        l.s("Файл", "File"),
    ];
    o += &(head.map(q).join(sep) + "\r\n");
    for (p, r) in rows {
        let path = p.display().to_string();
        let cells: [String; 10] = match r {
            Ok(r) => [
                l.verdict(r.verdict).into(),
                l.reason(r),
                r.cutoff.map_or(String::new(), |c| l.num(c as f64 / 1000.0, 1)),
                r.info.codec.clone(),
                r.info.rate.to_string(),
                r.info.bits.map_or(String::new(), |b| b.to_string()),
                r.info.kbps.to_string(),
                time(r.info.seconds),
                r.info.bad_packets.to_string(),
                path,
            ],
            Err(e) => {
                let mut c: [String; 10] = Default::default();
                c[0] = l.s("Ошибка", "Error").into();
                c[1] = l.fail(*e).into();
                c[9] = path;
                c
            }
        };
        o += &(cells.map(|c| q(&c)).join(sep) + "\r\n");
    }
    o
}

/// Режим без окна.
pub fn batch(out: &Path, paths: Vec<PathBuf>) -> i32 {
    let stop = Arc::new(AtomicBool::new(false));
    let mut files = Vec::new();
    scan::expand(paths, &stop, |b| files.extend(b));
    let (tx, rx) = mpsc::channel();
    let queue = Queue::default();
    scan::start_workers(&queue, &tx, || {});
    queue.push(files.iter().enumerate().map(|(i, p)| (i as u64, p.clone(), stop.clone())));
    let mut res: Vec<_> = files.iter().map(|_| Err(Fail::Cancelled)).collect();
    for m in rx.iter().take(files.len()) {
        if let Msg::Done(i, r) = m {
            res[i as usize] = r;
        }
    }
    let mut rows: Vec<_> = files.iter().map(|p| p.as_path()).zip(&res).collect();
    rows.sort_by_key(|(_, r)| r.as_ref().map_or(9, |r| r.verdict as u8));
    match std::fs::write(out, csv(Lang::system(), rows.into_iter())) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}
