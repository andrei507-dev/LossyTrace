//! Декодирование, расчёт спектра, поиск среза частот и заключение.
use realfft::RealFftPlanner;
use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{self, CodecRegistry, CodecType, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SErr;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub const EXTENSIONS: &[&str] = &[
    "flac", "wav", "wave", "aif", "aiff", "aifc", "mp3", "mp2", "m4a", "m4b", "mp4", "aac", "ogg", "oga", "opus",
    "mka", "caf",
];

pub fn is_audio(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fail {
    Open,
    Format,
    Codec,
    NoSound,
    Cancelled,
}

/// Порядок важен: по нему сортируется таблица (подозрительные выше).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Verdict {
    Fake,
    Doubt,
    Unclear,
    Good,
    Lossy,
}

#[derive(Clone, Debug)]
pub enum Reason {
    /// lossless, резкий срез; примерный битрейт источника
    Transcoded(&'static str),
    /// срез есть, но слабый
    WeakCliff,
    /// срез около 20 кГц: MP3 320 или особенность мастеринга
    MaybeHighBitrate,
    /// 88,2+ кГц, но выше ~22/24 кГц пусто
    Upsampled(&'static str),
    /// в записи почти нет верхов, судить не по чему
    LittleTreble,
    FullRange,
    /// сжатый файл, срез соответствует битрейту
    LossyNormal,
    /// битрейт высокий, а срез как у низкого
    LossyInflated(&'static str),
}

#[derive(Clone, Debug)]
pub struct Info {
    pub codec: String,
    pub lossless: bool,
    pub rate: u32,
    pub bits: Option<u32>,
    pub seconds: f64,
    pub kbps: u32,
    pub bad_packets: u32,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub info: Info,
    /// резкий срез, Гц
    pub cutoff: Option<f32>,
    /// насколько падает уровень на срезе, дБ
    pub drop_db: f32,
    pub verdict: Verdict,
    pub reason: Reason,
}

/// Спектрограмма: `cols` столбцов по `bins` полос, дБ.
#[derive(Clone)]
pub struct Spectrogram {
    pub cols: usize,
    pub bins: usize,
    pub db: Vec<f32>,
    pub nyquist: f32,
    pub seconds: f64,
}

struct Frames {
    /// мощность по полосам, кадр за кадром
    pow: Vec<f32>,
    bands: usize,
}

/// Считает спектры по мере поступления звука. Память ограничена: когда кадров
/// становится слишком много, оставляем каждый второй и удваиваем шаг.
struct Collector {
    fft: std::sync::Arc<dyn realfft::RealToComplex<f32>>,
    window: Vec<f32>,
    size: usize,
    group: usize,
    bands: usize,
    hop: usize,
    max_frames: usize,
    ring: [Vec<f32>; 2],
    skip: usize,
    pow: Vec<f32>,
    inp: Vec<f32>,
    out: Vec<realfft::num_complex::Complex<f32>>,
    scratch: Vec<realfft::num_complex::Complex<f32>>,
}

impl Collector {
    fn new(rate: u32, group: usize, hop_mul: f32, max_frames: usize) -> Self {
        let size = match rate {
            0..=50_000 => 4096,
            50_001..=100_000 => 8192,
            _ => 16384,
        };
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(size);
        let window: Vec<f32> = (0..size)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / size as f32).cos())
            .collect();
        let (inp, out, scratch) = (fft.make_input_vec(), fft.make_output_vec(), fft.make_scratch_vec());
        Self {
            fft,
            window,
            size,
            group,
            bands: size / 2 / group,
            hop: (size as f32 * hop_mul) as usize,
            max_frames,
            ring: [Vec::new(), Vec::new()],
            skip: 0,
            pow: Vec::new(),
            inp,
            out,
            scratch,
        }
    }

    fn push(&mut self, samples: &[f32], ch: usize) {
        let n = samples.len() / ch;
        let from = self.skip.min(n);
        self.skip -= from;
        let used = ch.min(2);
        for c in 0..used {
            self.ring[c].extend(samples[from * ch..].iter().skip(c).step_by(ch));
        }
        let mut pos = 0;
        while self.ring[0].len() - pos >= self.size {
            self.frame(pos, used);
            pos += self.hop;
            if self.pow.len() / self.bands >= self.max_frames {
                let b = self.bands;
                let half = self.max_frames / 2;
                for i in 0..half {
                    self.pow.copy_within(2 * i * b..(2 * i + 1) * b, i * b);
                }
                self.pow.truncate(half * b);
                self.hop *= 2;
            }
            if pos > self.ring[0].len() {
                self.skip = pos - self.ring[0].len();
                pos = self.ring[0].len();
            }
        }
        for r in &mut self.ring[..used] {
            r.drain(..pos);
        }
    }

    fn frame(&mut self, pos: usize, used: usize) {
        let base = self.pow.len();
        self.pow.resize(base + self.bands, 0.0);
        // синус полной громкости = 0 дБ
        let norm = (4.0 / self.size as f32).powi(2) / used as f32;
        for c in 0..used {
            for ((d, s), w) in self.inp.iter_mut().zip(&self.ring[c][pos..]).zip(&self.window) {
                *d = if s.is_finite() { s * w } else { 0.0 };
            }
            let _ = self.fft.process_with_scratch(&mut self.inp, &mut self.out, &mut self.scratch);
            for (p, g) in self.pow[base..].iter_mut().zip(self.out.chunks_exact(self.group)) {
                *p += g.iter().map(|z| z.norm_sqr()).sum::<f32>() * norm;
            }
        }
    }

    /// Для очень коротких файлов дополняем тишиной, чтобы был хотя бы один кадр.
    fn finish(mut self) -> Frames {
        if self.pow.is_empty() && !self.ring[0].is_empty() {
            let used = if self.ring[1].is_empty() { 1 } else { 2 };
            for r in &mut self.ring[..used] {
                r.resize(self.size, 0.0);
            }
            self.frame(0, used);
        }
        Frames { pow: self.pow, bands: self.bands }
    }
}

fn registry() -> &'static CodecRegistry {
    static R: std::sync::OnceLock<CodecRegistry> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        let mut r = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut r);
        r.register_all::<symphonia_adapter_libopus::OpusDecoder>();
        r
    })
}

fn codec_name(c: CodecType) -> (String, bool) {
    use codecs::*;
    match c {
        CODEC_TYPE_FLAC => ("FLAC".into(), true),
        CODEC_TYPE_ALAC => ("ALAC".into(), true),
        CODEC_TYPE_MP3 => ("MP3".into(), false),
        CODEC_TYPE_MP2 => ("MP2".into(), false),
        CODEC_TYPE_MP1 => ("MP1".into(), false),
        CODEC_TYPE_AAC => ("AAC".into(), false),
        CODEC_TYPE_VORBIS => ("Vorbis".into(), false),
        CODEC_TYPE_OPUS => ("Opus".into(), false),
        _ => match registry().get_codec(c) {
            Some(d) if d.short_name.starts_with("pcm") => ("PCM".into(), true),
            Some(d) if d.short_name.starts_with("adpcm") => ("ADPCM".into(), false),
            Some(d) => (d.short_name.to_string(), false),
            None => ("?".into(), false),
        },
    }
}

fn decode(path: &Path, stop: &AtomicBool, make: impl Fn(u32) -> Collector) -> Result<(Info, Frames), Fail> {
    let file = File::open(path).map_err(|_| Fail::Open)?;
    let mss = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions { buffer_len: 1 << 18 });
    let mut hint = Hint::new();
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    hint.with_extension(&ext);
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|_| Fail::Format)?;
    let mut fmt = probed.format;
    let track = fmt
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL && t.codec_params.sample_rate.is_some())
        .or_else(|| fmt.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL))
        .ok_or(Fail::Codec)?;
    let (tid, params) = (track.id, track.codec_params.clone());
    let mut dec = registry().make(&params, &DecoderOptions::default()).map_err(|_| Fail::Codec)?;
    let (mut name, lossless) = codec_name(params.codec);
    if name == "PCM" {
        name = match ext.as_str() {
            "wav" | "wave" => "WAV".into(),
            "aif" | "aiff" | "aifc" => "AIFF".into(),
            _ => name,
        };
    }

    let mut col: Option<Collector> = None;
    let mut buf: Option<SampleBuffer<f32>> = None;
    let (mut rate, mut ch, mut total, mut bytes, mut bad) = (0u32, 0usize, 0u64, 0u64, 0u32);
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(Fail::Cancelled);
        }
        let pkt = match fmt.next_packet() {
            Ok(p) => p,
            Err(SErr::DecodeError(_)) => {
                bad += 1;
                if bad > 10_000 {
                    break;
                }
                continue;
            }
            Err(_) => break,
        };
        if pkt.track_id() != tid {
            continue;
        }
        let audio = match dec.decode(&pkt) {
            Ok(a) => a,
            Err(SErr::DecodeError(_)) => {
                bad += 1;
                continue;
            }
            Err(SErr::ResetRequired) => {
                dec.reset();
                continue;
            }
            Err(_) => break,
        };
        let spec = *audio.spec();
        if audio.frames() == 0 {
            continue;
        }
        if col.is_none() {
            rate = spec.rate;
            ch = spec.channels.count().max(1);
            col = Some(make(rate));
        }
        if spec.rate != rate || spec.channels.count() != ch {
            continue; // параметры изменились посреди файла
        }
        bytes += pkt.buf().len() as u64;
        total += audio.frames() as u64;
        let need = audio.frames() * ch;
        if buf.as_ref().map_or(true, |b| b.capacity() < need) {
            buf = Some(SampleBuffer::new(audio.capacity().max(audio.frames()) as u64, spec));
        }
        let b = buf.as_mut().unwrap();
        b.copy_interleaved_ref(audio);
        col.as_mut().unwrap().push(b.samples(), ch);
    }
    let col = col.ok_or(Fail::NoSound)?;
    let seconds = total as f64 / rate as f64;
    let info = Info {
        codec: name,
        lossless,
        rate,
        bits: if lossless { params.bits_per_sample } else { None },
        seconds,
        kbps: (bytes as f64 * 8.0 / seconds.max(0.001) / 1000.0).round() as u32,
        bad_packets: bad,
    };
    Ok((info, col.finish()))
}

fn guarded<T>(f: impl FnOnce() -> Result<T, Fail>) -> Result<T, Fail> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(Err(Fail::Format))
}

pub fn analyse(path: &Path, stop: &AtomicBool) -> Result<Report, Fail> {
    guarded(|| {
        let (info, fr) = decode(path, stop, |r| Collector::new(r, 4, 2.0, 4096))?;
        judge(info, fr)
    })
}

pub fn spectrogram(path: &Path, stop: &AtomicBool) -> Result<Spectrogram, Fail> {
    guarded(|| {
        // bands всегда 1024 вне зависимости от размера окна
        let (info, fr) = decode(path, stop, |r| {
            let g = match r {
                0..=50_000 => 2,
                50_001..=100_000 => 4,
                _ => 8,
            };
            Collector::new(r, g, 0.25, 3000)
        })?;
        let cols = fr.pow.len() / fr.bands;
        Ok(Spectrogram {
            cols,
            bins: fr.bands,
            db: fr.pow.iter().map(|p| 10.0 * (p + 1e-20).log10()).collect(),
            nyquist: info.rate as f32 / 2.0,
            seconds: info.seconds,
        })
    })
}

/// Усреднённый спектр (дБ) по кадрам, где больше всего энергии в верхних частотах:
/// тихие места ничего не говорят о срезе и только размывают картину.
fn average(fr: &Frames, df: f32) -> Option<Vec<f32>> {
    let b = fr.bands;
    let n = fr.pow.len() / b;
    let (lo, hi) = ((7_000.0 / df) as usize, (14_000.0 / df) as usize);
    let (lo, hi) = (lo.min(b - 1), hi.min(b));
    let mut order: Vec<(f32, usize)> = (0..n)
        .map(|i| {
            let row = &fr.pow[i * b..(i + 1) * b];
            (row[lo..hi].iter().sum::<f32>() + 1e-6 * row.iter().sum::<f32>(), i)
        })
        .filter(|(e, _)| *e > 1e-14)
        .collect();
    if order.is_empty() {
        return None;
    }
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    let take = (order.len() * 3 / 10).max(8).min(order.len());
    let mut avg = vec![0f32; b];
    for &(_, i) in &order[..take] {
        for (a, p) in avg.iter_mut().zip(&fr.pow[i * b..(i + 1) * b]) {
            *a += 10.0 * (p + 1e-15).log10();
        }
    }
    avg.iter_mut().for_each(|a| *a /= take as f32);
    Some(avg)
}

struct Cliff {
    hz: f32,
    drop: f32,
}

/// Ищет «обрыв»: до него сигнал есть, после него до самого верха ничего.
fn find_cliff(l: &[f32], df: f32) -> Option<Cliff> {
    let nyq = l.len() as f32 * df;
    let idx = |hz: f32| ((hz / df) as usize).min(l.len());
    let mean = |a: usize, b: usize| l[a..b].iter().sum::<f32>() / (b - a).max(1) as f32;
    let top = idx(nyq - 150.0);
    let mut best: Option<Cliff> = None;
    // ниже 10 кГц «обрывы» бывают и у обычных инструментов
    let mut i = idx(10_000.0);
    while i < idx(nyq - 700.0) {
        let f = i as f32 * df;
        let below = mean(idx(f - 900.0), idx(f - 150.0));
        let above = mean(idx(f + 150.0), idx(f + 900.0).min(top));
        let drop = below - above;
        if drop > 12.0 {
            let steep = mean(idx(f - 350.0), idx(f - 150.0)) - mean(idx(f + 150.0), idx(f + 350.0));
            // выше обрыва сигнал не должен возвращаться
            let w = idx(400.0).max(2);
            let back = l[idx(f + 150.0)..top].chunks(w).map(|c| c.iter().sum::<f32>() / c.len() as f32).fold(f32::MIN, f32::max);
            if steep > 9.0 && back < below - 0.6 * drop && best.as_ref().map_or(true, |b| drop > b.drop) {
                best = Some(Cliff { hz: f, drop });
            }
        }
        i += 1;
    }
    // уточняем положение: последняя точка выше середины обрыва
    if let Some(c) = &mut best {
        let mid = (mean(idx(c.hz - 900.0), idx(c.hz - 150.0)) + mean(idx(c.hz + 150.0), idx(c.hz + 900.0).min(top))) / 2.0;
        if let Some(k) = (idx(c.hz - 400.0)..idx(c.hz + 400.0)).rev().find(|&k| l[k] > mid) {
            c.hz = (k + 1) as f32 * df;
        }
    }
    best
}

fn source_guess(hz: f32) -> &'static str {
    match hz as u32 {
        0..=11_500 => "≤ 64",
        11_501..=15_400 => "~96",
        15_401..=16_600 => "~128",
        16_601..=17_800 => "128–160",
        17_801..=19_100 => "~192",
        19_101..=20_150 => "224–256",
        _ => "~320",
    }
}

fn judge(info: Info, fr: Frames) -> Result<Report, Fail> {
    let df = info.rate as f32 / 2.0 / fr.bands as f32;
    let nyq = info.rate as f32 / 2.0;
    let l = average(&fr, df).ok_or(Fail::NoSound)?;
    let cliff = find_cliff(&l, df);
    let extent = l.windows(5).rposition(|w| w.iter().sum::<f32>() / 5.0 > -110.0).map_or(0.0, |k| (k + 5) as f32 * df);
    let (cut, drop) = cliff.map_or((None, 0.0), |c| (Some(c.hz), c.drop));

    let (verdict, reason) = if info.lossless {
        match cut {
            // обычный фильтр АЦП/ресемплера у самой границы — это норма
            Some(f) if info.rate <= 50_000 && f > 20_650.0 => (Verdict::Good, Reason::FullRange),
            Some(f) if nyq < 20_000.0 && f > nyq * 0.93 => (Verdict::Unclear, Reason::LittleTreble),
            Some(f) if f > 26_500.0 => (Verdict::Good, Reason::FullRange),
            Some(f) if f > 20_650.0 => (
                if drop < 18.0 { Verdict::Doubt } else { Verdict::Fake },
                Reason::Upsampled(if f <= 22_600.0 { "44.1" } else { "44.1–48" }),
            ),
            Some(_) if drop < 18.0 => (Verdict::Doubt, Reason::WeakCliff),
            Some(f) if f > 19_800.0 => (Verdict::Doubt, Reason::MaybeHighBitrate),
            Some(f) => (Verdict::Fake, Reason::Transcoded(source_guess(f))),
            None if extent < 16_500.0 => (Verdict::Unclear, Reason::LittleTreble),
            None => (Verdict::Good, Reason::FullRange),
        }
    } else {
        // какой срез минимально ожидаем при таком битрейте
        let expect = match (info.codec.as_str(), info.kbps) {
            ("MP3", 300..) => 18_900.0,
            ("MP3", 240..) => 18_200.0,
            ("MP3", 180..) => 16_700.0,
            ("AAC", 240..) => 16_700.0,
            _ => 0.0,
        };
        match cut {
            Some(f) if info.rate >= 44_100 && f < expect => {
                // LAME сам убирает всё выше 16 кГц, если там почти тишина: это не подделка
                let quiet_top = (15_600.0..16_300.0).contains(&f) && drop < 38.0;
                if quiet_top || drop < 20.0 {
                    (Verdict::Unclear, Reason::LittleTreble)
                } else {
                    (Verdict::Fake, Reason::LossyInflated(source_guess(f)))
                }
            }
            _ => (Verdict::Lossy, Reason::LossyNormal),
        }
    };
    Ok(Report { info, cutoff: cut, drop_db: drop, verdict, reason })
}
