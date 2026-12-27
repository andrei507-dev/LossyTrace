## Quick start

- Drop a music folder or separate files into the window. The “Open folder…” and “Open files…” buttons work too. Subfolders are included.
- Wait while the files are checked. Progress is shown at the bottom of the window.
- Look at the “Verdict” column: the most suspicious files are at the top.
- Click a row to see its spectrogram, a “portrait” of the sound, at the bottom.

Why this is useful. MP3 and other lossy formats throw away part of the sound, most often the highest frequencies. If such a file is later saved as FLAC or WAV, it gets bigger, but what was lost does not come back. The program looks for traces of that loss.

The program only reads your files and never changes them.

## What each verdict means

### Suspicious

The high frequencies stop abruptly, as they do in lossy files. The details in the table tell you what looks wrong:

- **Looks made from a lossy file.** The file is a lossless FLAC or WAV, but its cutoff is like that of an MP3 or a similar format. The bitrate shown is approximate.
- **Looks upsampled.** The file has a high sample rate, such as 96 kHz, but its upper part is empty. It was probably stretched from ordinary 44.1 or 48 kHz.
- **Looks re-encoded.** This is an MP3 or AAC with a high bitrate but a cutoff typical of a low one. It was probably compressed twice.

**What to do:** do not treat the file as a true original. If it matters to you, look for another source. Do not delete a file because of the verdict alone: look at the spectrogram and listen first.

### Doubtful

There is a cutoff, but it is weak or sits near 20 kHz. This happens both with files made from MP3 320 and with honest recordings whose top end was removed before release.

**What to do:** look at the spectrogram and compare it with other songs from the same album. If you have another source, compare with that.

### Unclear

The recording has too little treble to judge by its spectrum. This does not mean the file is bad: old, quiet or calm recordings can be like this.

**What to do:** nothing. This verdict is neither for nor against the file.

### Clean

There is no suspicious cutoff.

**Important: “Clean” means “no traces found”, not “definitely an original”.** Well-compressed files often leave no visible cutoff. A FLAC made from AAC 256 or MP3 V0 is usually not detected and is marked “Clean”.

**What to do:** if you need to be sure, get your music from a source you trust.

### Lossy, normal

An ordinary MP3, AAC, OGG or Opus file. There is no sign of an inflated bitrate.

**What to do:** nothing. But it is still a lossy file, not a lossless original.

### Error

The file could not be checked: it is damaged, has no sound, or its format is not supported. The reason is in the “Details” column.

## How to read the spectrogram

- **Left to right** is time, from the start of the recording to the end.
- **Bottom to top** is pitch, in kilohertz (kHz). Bass is at the bottom; the finest sounds, such as the hiss of cymbals and “air”, are at the top.
- **Color** shows loudness. Black and dark purple: almost silence. Red and orange: louder. Yellow and near-white: loudest. The strip on the right shows which level in decibels (dB) each color stands for. The closer the number is to zero, the louder the sound.
- **The light blue dashed line** marks the cutoff: above it the sound drops away sharply. If there is no line, no sharp cutoff was found.
- **The “Average level” graph** on the right shows how much sound there is on average at each pitch. The further right the orange line goes, the louder. A smooth slope to the left is usual for music. A sharp step means a cutoff.

Point the mouse at the spectrogram to see the time, frequency and loudness at that spot.

The word “drop” above the picture shows by how many decibels the level falls at the cutoff. The larger the number, the sharper the cutoff.

A cutoff line is not a verdict by itself. In an ordinary 44.1 or 48 kHz file, the program treats a cutoff above 20.65 kHz as normal.

## Typical cutoffs

The hints below are for lossless files: FLAC, WAV, AIFF, ALAC. The numbers are approximate, because different programs compress differently.

- **Around 16 kHz.** Looks like an MP3 at about 128 kbps. The empty area at the top is usually easy to see.
- **Around 19 kHz.** Looks like an MP3 at about 192 kbps, or 224–256 if slightly above 19 kHz.
- **Around 20 kHz.** Possibly MP3 320, but an honest recording whose top end was removed on purpose looks the same. That is why a cutoff from 19.8 to 20.65 kHz is only “Doubtful”.
- **Full spectrum.** The sound reaches almost to the very top with no sharp cutoff. There are no traces of compression, but this does not prove the file is an original.

In MP3 files themselves a cutoff is usual and is nothing bad. The program compares it with the bitrate. For MP3 at 300 kbps and above it expects a cutoff no lower than 18.9 kHz; from 240, no lower than 18.2; from 180, no lower than 16.7. For AAC at 240 kbps and above it expects no lower than 16.7 kHz.

For OGG, Opus, and MP3 or AAC at lower bitrates, the cutoff is not compared with the bitrate. They always get “Lossy, normal”.

## Why the program can be wrong

The program does not know where a file came from. It sees only the spectrum, so it can be wrong in both directions.

- **It can miss a fake.** AAC 256 and MP3 V0 often keep nearly all the high frequencies and leave no traces.
- **It can suspect an honest file.** The top end may have been removed during recording or before release. In the spectrum this looks the same as compression.
- **It does not look for cutoffs below 10 kHz.** Ordinary instruments can have such drops too.
- **The source bitrate is approximate.** It is guessed from the height of the cutoff.
- **The verdict does not say whether a recording sounds good.** It is only about traces of compression.

So a verdict is a reason to take a closer look, not a final judgment.

## Mouse and keys

- **Click a row:** show the spectrogram.
- **Double-click:** open the file in your player.
- **Right-click:** a menu with “Play”, “Show in folder” and “Copy path”.
- **Up and Down arrows:** go to the next or previous file. While the cursor is in the search box, the arrows do not move through the list.
- **Click a column header:** sort. Click again to reverse the order. The “Details” column cannot be sorted.
- **The border between the table and the spectrogram:** drag it to change the size.
- **The “Back to list” button or the Esc key:** hide the spectrogram so that the list fills the window again.
- **F1 (Fn+F1 on a Mac):** open this help. **Esc:** close it.

The “Suspicious only” box keeps the “Suspicious” and “Doubtful” files in the list. The “Search” box looks in file and folder names.

## Saving results

- **Table.** The “Save table…” button creates a CSV file that opens in Excel. It contains what the list shows now, including the effect of the search and the “Suspicious only” box.
- **Picture.** The “Save image…” button saves the spectrogram of the selected file as PNG. The picture includes the file name, the verdict and the details, so you can show it to others right away. It is always 1800 by 1200 pixels, whatever the size of the window.

### Running without a window

For those who use the command line. The program checks a folder and writes the table straight away:

- Windows: LossyTrace.exe --csv report.csv "D:\Music"
- Mac: /Applications/LossyTrace.app/Contents/MacOS/LossyTrace --csv report.csv ~/Music

You can list several folders and files. The table is in Russian if your system is in Russian, otherwise in English. If a file with that name already exists, it is replaced.

## Formats and limits

**Supported:** FLAC, WAV, AIFF, ALAC, MP3, AAC (including M4A), OGG Vorbis and Opus, and sound in these formats inside MP4 and MKA files.

**Not supported:** WMA, APE, WavPack and DSD. When you check a folder, such files are simply skipped. MP2 and CAF files do appear in the list, but this version cannot open them and shows an error.

- HE-AAC (also called AAC+) is read without the upper half of its spectrum. The cutoff shown for such files is lower than the real one.
- If there are more than two channels, only the first two are checked.
- If a file has several audio tracks, only one is checked.
- The program checks an even sample along the whole length of a recording, not every moment.

## About

**LossyTrace**, version {version}

Looks for traces of lossy compression in music files and helps you tell whether a file resembles a true original. It needs no installation and no internet connection, and your files are never sent anywhere.

© 2026 andrei507-dev

The program is free, under the MIT license: you may use, change and share it as long as you keep the author’s name. There is no warranty.

Program page, new versions and source code:

https://github.com/andrei507-dev/LossyTrace

The program is written in Rust. The window is built with egui, sound is read by Symphonia and libopus, and the spectrum is computed by RealFFT. The full list of libraries and their licenses:

https://github.com/andrei507-dev/LossyTrace/blob/main/THIRD-PARTY-LICENSES.txt
