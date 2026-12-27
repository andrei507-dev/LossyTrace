# LossyTrace

Прежнее имя: Spectroscope (сменено 27.12.2026: занято похожими программами). Папка проекта пока называется по-старому.

Программа для Windows 10/11 x64 и Mac: проверяет качество аудио по спектру. Находит срез высоких частот
и показывает, какие файлы похожи на перекодированные. Rust, egui/eframe 0.31, интерфейс на русском и английском.
С автором общаться по-русски.

## Структура
- `src/main.rs`: запуск окна или режима без окна (`--csv`)
- `src/analysis.rs`: декодирование, спектр, поиск среза (`find_cliff`), правила оценки (`judge`)
- `src/scan.rs`: обход папок, очередь, рабочие потоки
- `src/app.rs`: главное окно; `src/plot.rs`: спектрограмма
- `src/picture.rs`: картинка PNG, рисуется вне окна (OpenGL), 1800×1200
- `src/help.rs`: окно справки; тексты в `src/help_ru.md` и `src/help_en.md`, встроены через `include_str!`
- `src/lang.rs`: все тексты интерфейса, в том числе подсказки к оценкам
- `src/report.rs`: таблица CSV
- `build.rs`, `assets/`: значок и сведения об exe

## Сборка
Нужны Rust (msvc), MSVC Build Tools и CMake: из исходников собирается libopus.
CMake есть в составе Build Tools, но не в PATH. Для Git Bash:

```bash
export PATH="$PATH:/c/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin"
cargo build --release
cargo test --release
```

Результат: `target/release/LossyTrace.exe`. Запущенную программу перед сборкой закрыть, иначе exe занят.

Проверка без окна: `LossyTrace.exe --csv отчёт.csv "D:\Музыка"`.

Версия для публикации собирается без личных путей внутри exe, в отдельную папку:

```bash
CFLAGS="-d1trimfile:$(cygpath -w ~)\\" RUSTFLAGS="--remap-path-prefix=$(cygpath -w ~)=~ --remap-path-prefix=$(cygpath -w "$PWD")=." cargo build --release --target-dir target/dist
```

Выпуск: поднять версию в `Cargo.toml` и `Cargo.lock`, отправить метку `vX.Y.Z`. GitHub (`.github/workflows/build.yml`)
соберёт Windows и Mac и создаст Release. Отправка ветки `test` делает то же без выпуска и ещё проверяет
программу на Mac (`tools/mac_check.sh`): снимки экрана попадают в ветку `mac-check`, после просмотра её и `test` удалить. Своего Mac для проверки нет.

После смены зависимостей: `python tools/licenses.py` обновляет `THIRD-PARTY-LICENSES.txt`.
Файл прикладывается к каждому выпуску на GitHub рядом с exe.

## Важно
- Репозиторий публичный: https://github.com/andrei507-dev/LossyTrace. Никаких личных данных, почта в коммитах только noreply.
- Лицензия MIT (с версии 0.1.1), автор везде andrei507-dev.
- «Чисто» значит «следов не видно», а не «точно оригинал»: FLAC из AAC 256 и MP3 V0 обычно не распознаётся.
  Интерфейс и справка должны говорить об этом прямо.
- Пороги в `analysis.rs` подобраны на тестовых файлах. Не менять без причины и без проверки на примерах.
- Все тексты интерфейса на двух языках, через `lang.rs`. Справка: оба файла `help_*.md` менять вместе.
- Факты в справке брать из кода. Если меняются пороги, форматы или клавиши, обновить справку и README.
- Программа остаётся одним exe (на Mac одним .app) без установки: никаких внешних файлов рядом.

## Разметка справки
`help.rs` понимает только: `## раздел`, `### подраздел`, `- пункт`, `**жирный**`,
строка-ссылка `https://…`, `{version}` (в обычном абзаце), абзацы через пустую строку.
Одна строка файла = один абзац или пункт.
