# LossyTrace

[English](#english)

Программа для Windows 10/11 x64 и Mac. Проверяет качество аудио по спектру и показывает, какие файлы FLAC и WAV
похожи на сделанные из MP3 или другого сжатого формата. Интерфейс на русском и английском.

![Пример: спектрограмма с найденным срезом](docs/example.png)

## Скачать
Готовая программа лежит в разделе [Releases](https://github.com/andrei507-dev/LossyTrace/releases), установка не нужна.

**Windows.** Скачайте `LossyTrace.exe` и запустите. Файл не подписан цифровой подписью, поэтому Windows при первом запуске может показать предупреждение.

**Mac** (macOS 11 или новее, процессоры Apple и Intel). Скачайте `LossyTrace-…-mac.zip`, распакуйте и перенесите `LossyTrace.app` в «Программы».
Программа не проверена компанией Apple, поэтому в первый раз Mac её остановит. Закройте сообщение, откройте «Системные настройки»,
«Конфиденциальность и безопасность», внизу нажмите «Всё равно открыть» ([как это сделать](https://support.apple.com/ru-ru/102445)). Дальше она запускается как обычно.

## Использование
Перетащите папку или файлы в окно. Клик по строке показывает спектрограмму, двойной клик запускает файл,
стрелки вверх/вниз листают список, правая кнопка открывает меню,
кнопка «К списку» или Esc убирает спектрограмму. Подробная справка: кнопка «Справка» или F1 (на Mac Fn+F1).

Без окна: `LossyTrace.exe --csv отчёт.csv "D:\Музыка"`,
на Mac `/Applications/LossyTrace.app/Contents/MacOS/LossyTrace --csv отчёт.csv ~/Music`

## Оценки
- **Подозрительно**: резкий срез частот, как у сжатых файлов, или завышенная частота дискретизации.
- **Сомнительно**: слабый срез или срез около 20 кГц (MP3 320 или особенность мастеринга).
- **Неясно**: в записи мало высоких частот, по спектру судить нельзя.
- **Чисто**: подозрительного среза нет. Это не доказательство: AAC 256 и MP3 V0 часто не оставляют следов.
- **Сжатый, норма**: обычный MP3/AAC/OGG/Opus без признаков завышенного битрейта.

## Ограничения
- HE-AAC (AAC+) декодируется без верхней половины спектра, срез для него занижен.
- WMA, APE, WavPack, DSD, MP2 и CAF не поддерживаются.

## Сборка
`cargo build --release` (нужны Rust, компилятор C и CMake: из них собирается libopus).
Выпуски для Windows и Mac собирает GitHub по метке версии вида `v0.1.1` (`.github/workflows/build.yml`).

## Код
- `src/analysis.rs`: декодирование, поиск среза, правила оценки
- `src/scan.rs`: обход папок и рабочие потоки
- `src/app.rs`, `src/plot.rs`: окно и спектрограмма
- `src/picture.rs`: картинка для сохранения
- `src/help.rs`: окно справки, тексты в `src/help_ru.md` и `src/help_en.md`
- `src/lang.rs`: все тексты интерфейса
- `src/report.rs`: таблица CSV

## Лицензия
[MIT](LICENSE), © 2026 andrei507-dev. Библиотеки, из которых собрана программа, распространяются под своими лицензиями:
[THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

---

# English

A program for Windows 10/11 x64 and Mac. It checks audio quality by spectrum and shows which FLAC and WAV files
look like they were made from MP3 or another lossy format. The interface is in English and Russian.

**Download** from [Releases](https://github.com/andrei507-dev/LossyTrace/releases), no installation needed.
- Windows: `LossyTrace.exe`. It is not digitally signed, so Windows may show a warning the first time you run it.
- Mac (macOS 11 or later, Apple and Intel processors): `LossyTrace-…-mac.zip`. Unpack it and move `LossyTrace.app` to Applications.
  The app is not checked by Apple, so allow it once under System Settings, Privacy & Security, [Open Anyway](https://support.apple.com/en-us/102445).

**Use:** drop a folder or files into the window and click a row to see its spectrogram. Press F1 (Fn+F1 on a Mac) for the full help.
Without a window: `LossyTrace.exe --csv report.csv "D:\Music"`

**Verdicts**
- **Suspicious**: a sharp treble cutoff, as in lossy files, or an inflated sample rate.
- **Doubtful**: a weak cutoff, or one near 20 kHz (MP3 320 or a mastering choice).
- **Unclear**: too little treble to judge by the spectrum.
- **Clean**: no suspicious cutoff. This is not proof: AAC 256 and MP3 V0 often leave no traces.
- **Lossy, normal**: an ordinary MP3/AAC/OGG/Opus file with no sign of an inflated bitrate.

**Not supported:** WMA, APE, WavPack, DSD, MP2 and CAF. For HE-AAC the cutoff shown is too low.

**Build:** `cargo build --release` (needs Rust, a C compiler and CMake for libopus).

License: [MIT](LICENSE), © 2026 andrei507-dev. Third-party components keep their own licenses: [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
