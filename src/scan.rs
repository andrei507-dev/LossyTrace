//! Обход папок, очередь файлов и рабочие потоки.
use crate::analysis::{self, Fail, Report, Spectrogram};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};

pub enum Msg {
    Found(u64, Vec<PathBuf>),
    ScanDone(u64),
    Done(u64, Result<Report, Fail>),
    Spectrum(u64, Result<Spectrogram, Fail>),
}

pub type Stop = Arc<AtomicBool>;
type Job = (u64, PathBuf, Stop);

#[derive(Clone, Default)]
pub struct Queue(Arc<(Mutex<VecDeque<Job>>, Condvar)>);

impl Queue {
    pub fn push(&self, jobs: impl IntoIterator<Item = Job>) {
        self.0 .0.lock().unwrap().extend(jobs);
        self.0 .1.notify_all();
    }
    pub fn clear(&self) {
        self.0 .0.lock().unwrap().clear();
    }
    fn pop(&self) -> Job {
        let mut q = self.0 .0.lock().unwrap();
        loop {
            if let Some(j) = q.pop_front() {
                return j;
            }
            q = self.0 .1.wait(q).unwrap();
        }
    }
}

/// Одно ядро оставляем системе, чтобы окно не подтормаживало.
pub fn threads() -> usize {
    let n = std::thread::available_parallelism().map_or(2, |n| n.get());
    n.saturating_sub(1).clamp(1, 16)
}

pub fn start_workers(queue: &Queue, tx: &Sender<Msg>, wake: impl Fn() + Send + Clone + 'static) {
    for _ in 0..threads() {
        let (queue, tx, wake) = (queue.clone(), tx.clone(), wake.clone());
        std::thread::spawn(move || loop {
            let (id, path, stop) = queue.pop();
            let res = analysis::analyse(&path, &stop);
            if tx.send(Msg::Done(id, res)).is_err() {
                return;
            }
            wake();
        });
    }
}

/// Раскрывает папки в список звуковых файлов.
pub fn expand(paths: Vec<PathBuf>, stop: &AtomicBool, mut each: impl FnMut(Vec<PathBuf>)) {
    let mut batch = Vec::new();
    for p in paths {
        if !p.is_dir() {
            batch.push(p);
            continue;
        }
        for e in walkdir::WalkDir::new(&p).sort_by_file_name().into_iter().flatten() {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            if e.file_type().is_file() && analysis::is_audio(e.path()) {
                batch.push(e.into_path());
                if batch.len() >= 200 {
                    each(std::mem::take(&mut batch));
                }
            }
        }
    }
    if !batch.is_empty() {
        each(batch);
    }
}
