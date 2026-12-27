//! Все тексты интерфейса на двух языках.
use crate::analysis::{Fail, Reason, Report, Verdict};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

impl Lang {
    pub fn system() -> Self {
        match sys_locale::get_locale() {
            Some(l) if l.to_ascii_lowercase().starts_with("ru") => Lang::Ru,
            _ => Lang::En,
        }
    }
    pub fn s(self, ru: &'static str, en: &'static str) -> &'static str {
        if self == Lang::Ru { ru } else { en }
    }
    pub fn num(self, v: f64, digits: usize) -> String {
        let s = format!("{v:.digits$}");
        if self == Lang::Ru { s.replace('.', ",") } else { s }
    }
    pub fn khz(self, hz: f32) -> String {
        format!("{} {}", self.num(hz as f64 / 1000.0, 1), self.s("кГц", "kHz"))
    }

    pub fn verdict(self, v: Verdict) -> &'static str {
        match v {
            Verdict::Fake => self.s("Подозрительно", "Suspicious"),
            Verdict::Doubt => self.s("Сомнительно", "Doubtful"),
            Verdict::Unclear => self.s("Неясно", "Unclear"),
            Verdict::Good => self.s("Чисто", "Clean"),
            Verdict::Lossy => self.s("Сжатый, норма", "Lossy, normal"),
        }
    }

    pub fn reason(self, r: &Report) -> String {
        let ru = self == Lang::Ru;
        match &r.reason {
            Reason::Transcoded(k) if ru => format!("Похоже, сделан из сжатого {k} кбит/с"),
            Reason::Transcoded(k) => format!("Looks made from a lossy file, {k} kbps"),
            Reason::WeakCliff => self
                .s("Слабый срез: возможно, из сжатого", "Weak cutoff: possibly transcoded")
                .into(),
            Reason::MaybeHighBitrate => self
                .s("Срез около 20 кГц: MP3 320 или мастеринг", "Cutoff near 20 kHz: MP3 320 or mastering")
                .into(),
            Reason::Upsampled(k) if ru => {
                format!("Похоже, частота завышена: исходно {} кГц", k.replace('.', ","))
            }
            Reason::Upsampled(k) => format!("Looks upsampled from {k} kHz"),
            Reason::LittleTreble => self
                .s("Мало верхов: по спектру не определить", "Too little treble to judge by spectrum")
                .into(),
            Reason::FullRange => self.s("Подозрительного среза нет", "No suspicious cutoff").into(),
            Reason::LossyNormal => self.s("Признаков завышенного битрейта нет", "No sign of an inflated bitrate").into(),
            Reason::LossyInflated(k) if ru => {
                format!("Похоже на пережатие: битрейт {}, срез как у {k}", r.info.kbps)
            }
            Reason::LossyInflated(k) => {
                format!("Looks re-encoded: bitrate {}, cutoff like {k}", r.info.kbps)
            }
        }
    }

    pub fn fail(self, f: Fail) -> &'static str {
        match f {
            Fail::Open => self.s("Файл не открывается", "Cannot open the file"),
            Fail::Format => self.s("Формат не распознан или файл повреждён", "Unknown format or damaged file"),
            Fail::Codec => self.s("Этот кодек не поддерживается", "Unsupported codec"),
            Fail::NoSound => self.s("В файле нет звука", "No sound in the file"),
            Fail::Cancelled => self.s("Остановлено", "Stopped"),
        }
    }
}

pub fn time(sec: f64) -> String {
    let s = sec.round() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
