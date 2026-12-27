#!/bin/bash
# Проверка готовой LossyTrace.app на Mac: оценки, окно, справка, место окна. Снимки попадают в папку check.
set -uo pipefail
mkdir -p check/audio; cd check
bin=../LossyTrace.app/Contents/MacOS/LossyTrace; bad=0
fail() { echo "ОШИБКА: $*"; bad=1; }
lipo -archs $bin; strings -a $bin | grep -c '/Users/' || true
# Шум на весь спектр и он же, сжатый в AAC и распакованный обратно в WAV.
python3 - <<'P'
import random,struct,wave
random.seed(1); w=wave.open('audio/clean.wav','wb'); w.setnchannels(2); w.setsampwidth(2); w.setframerate(44100)
n=44100*20*2; w.writeframes(struct.pack(f'<{n}h',*[random.randint(-9000,9000) for _ in range(n)])); w.close()
P
afconvert -f m4af -d aac -b 96000 audio/clean.wav audio/lossy.m4a
afconvert -f WAVE -d LEI16 audio/lossy.m4a audio/fake.wav
for a in arm64 x86_64; do
  arch -$a /usr/bin/true 2>/dev/null || { echo "$a на этом Mac не запускается"; continue; }
  arch -$a $bin --csv $a.csv audio || fail "без окна, $a"; done
cat x86_64.csv; [ ! -f arm64.csv ] || cmp arm64.csv x86_64.csv || fail "оценки на Apple и Intel разные"
grep -q 'Suspicious.*fake.wav' x86_64.csv || fail "fake.wav не распознан"
grep -q 'Clean.*clean.wav' x86_64.csv || fail "clean.wav не чистый"

ev() { osascript -e "tell application \"System Events\" to $1"; }
place() { osascript -e 'tell application "System Events" to tell process "LossyTrace" to get {position, size} of window 1'; }
start() { open ../LossyTrace.app --args "$PWD/audio"; sleep 8; osascript -e 'tell application "LossyTrace" to activate'; sleep 1; }
quit() {
  ev 'keystroke "q" using command down'
  for t in $(seq 20); do pgrep -x LossyTrace >/dev/null || { echo "закрылась за $t с"; return; }; sleep 1; done
  screencapture -x quit-$l.png; fail "не закрылась по Cmd+Q"; pkill -x LossyTrace; sleep 2
}
count() { osascript -e 'tell application "System Events" to tell process "LossyTrace" to count (windows)'; }
# Настоящий щелчок мышью: «click at» из System Events окно OpenGL не видит.
click() {
  osascript -l JavaScript -e "ObjC.import('CoreGraphics'); const p = \$.CGPointMake($1, $2);
    for (const t of [5, 5, 1, 2]) { \$.CGEventPost(0, \$.CGEventCreateMouseEvent(null, t, p, 0)); delay(0.2); }"
}
# Кнопка «Save image…» стоит у правого края, чуть ниже середины окна; высота подбирается.
save() {
  read -r x y w h <<< "$(place | tr -d ',')"
  for up in 5 0 10 -5 15; do
    [ $up = 0 ] && brew install -q cliclick >/dev/null 2>&1
    if [ $up = 5 ]; then click $((x+w-166)) $((y+h-(h-28)/2-up)); else cliclick "c:$((x+w-166)),$((y+h-(h-28)/2-up))"; fi; sleep 2
    [ "$(count)" -gt 1 ] && break
  done
  screencapture -x en-5-dialog.png
  [ "$(count)" -gt 1 ] || { fail "окно сохранения не открылось"; return; }
  ev 'key code 36'; sleep 4; screencapture -x en-6-saved.png
  p=$(find ~ -name fake.png -not -path '*/Library/*' 2>/dev/null | head -1)
  [ -n "$p" ] || { fail "картинка не сохранилась"; ev 'key code 53'; return; }
  mv "$p" en-7-picture.png; sips -g pixelWidth -g pixelHeight en-7-picture.png
}
for l in en ru; do
  defaults write io.github.andrei507-dev.lossytrace AppleLanguages "($l)"
  rm -rf ~/Library/Application\ Support/LossyTrace
  start; pgrep -x LossyTrace >/dev/null || fail "окно не открылось ($l)"
  screencapture -x $l-1-list.png
  ev 'key code 125'; sleep 6; screencapture -x $l-2-spectrum.png
  [ $l = en ] && save
  ev 'key code 122'; sleep 2; screencapture -x $l-3-help.png
  ev 'key code 53'; sleep 1
  ev 'key code 53'; sleep 1; screencapture -x $l-4-back.png
  a=$(place); quit; start; b=$(place); quit
  echo "место окна: $a -> $b"; [ -n "$a" ] && [ "$a" = "$b" ] || fail "окно сдвинулось"
done
ls ~/Library/Application\ Support/LossyTrace
ls ~/Library/Logs/DiagnosticReports 2>/dev/null | grep -i lossy && { cp ~/Library/Logs/DiagnosticReports/*ossy* .; fail "есть отчёт о падении"; }
rm -rf audio; exit $bad
