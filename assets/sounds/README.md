# Embedded sounds

Everything in this folder is compiled into `Rust-To-Do.exe` (`include_bytes!` in
`src/sound.rs`) and decoded with the pure-Rust `lewton` OGG Vorbis decoder (the `vorbis`
feature of `rodio`). Two independent sets live here.

## 1. Official Focus To-Do sounds — `focustodo/`

These are the **real audio files of the Focus To-Do app**, taken from the official
Focus To-Do Chrome extension (version **7.2.0**, extension id
`ngceodoilcgpmkijopinlkmohnfifjfb`), folder `WebContent/audio/`:

- 27 ringtones: `alm_*.mp3` (MPEG audio, 11.025–48 kHz, mono or stereo) -> `focustodo/alm_*.ogg`
- 15 calm loops: `bgm_*.m4a` (AAC, 44.1/48 kHz stereo) -> `focustodo/bgm_*.ogg`

The file names are the official keys written in lower-case; they are also the sound ids
used in `state.json` and `src/sound.rs` (e.g. `alm_timer`, `bgm_rain`). Display names,
order and durations come from the official extension (`WebContent/i18n/strings_en.txt`
and `settings/PomodoroSettings.js`).

The official set is 27 ringtones, 15 calm loops and two "silent" choices that are not
sounds and therefore have no file here: `alm_None` ("None") and `bgm_Mute` ("None").
`Complete.m4a` (task-completion chime), `Notification.m4a` and `VolumeTip.wav` belong
to other features and are not bundled.

### Conversion

Each source file was converted once with FFmpeg 9.1 (`libvorbis`), no trimming or
fades, metadata stripped:

```powershell
# Ringtones (alm_*.mp3)
ffmpeg -i alm_<Name>.mp3 -vn -ac 1 -ar 44100 -c:a libvorbis -q:a 5 -map_metadata -1 -fflags +bitexact alm_<name>.ogg
# Calm loops (bgm_*.m4a)
ffmpeg -i bgm_<Name>.m4a -vn -ac 1 -ar 44100 -c:a libvorbis -q:a 3 -map_metadata -1 -fflags +bitexact bgm_<name>.ogg
```

Result: OGG Vorbis, mono, 44.1 kHz; 27 ringtones (0.5–8.1 s, ~0.78 MB in total) and
15 calm loops (9 s–5 min 22 s, ~12.4 MB in total).

### How Rust-To-Do plays them

- **Ringtones** (`official_alarm`): decoded to mono 44.1 kHz, given a 3 ms fade-in and a
  20 ms fade-out (no click at the edges), peak-normalised to 0.82, and played once in
  full - the same clips as the official app, shortened only by the decoder's own
  gapless trimming of the MP3 padding.
- **Calm loops** (`official_calm`): decoded, level-matched to the other calm sounds
  (soft-limited RMS 0.09), and looped from first sample to last, as in Focus To-Do
  (`loop = true` in the official player). Most of the official files already loop
  cleanly; when the jump between the last and first sample is larger than a normal
  sample step (e.g. Cafe, Brown Noise, Library, Wilderness) the last 0.25 s are blended
  into the opening with an equal-power crossfade so the seam is inaudible.

### Source file list

| OGG file (`focustodo/`) | Official key | Official name | Clip |
| --- | --- | --- | --- |
| `alm_timer.ogg` | `alm_Timer` | Timer | 4.7 s |
| `alm_bell1.ogg` | `alm_Bell1` | Bell1 | 1.2 s |
| `alm_bell2.ogg` | `alm_Bell2` | Bell2 | 1.4 s |
| `alm_beeps.ogg` | `alm_Beeps` | Beeps | 1.3 s |
| `alm_bicyclebell.ogg` | `alm_BicycleBell` | Bicycle Bell | 5.6 s |
| `alm_toynoisemakerhonk.ogg` | `alm_ToyNoisemakerHonk` | Toy Noisemaker Honk | 1.2 s |
| `alm_clownhorn.ogg` | `alm_ClownHorn` | Clown Horn | 2.4 s |
| `alm_drumcymbalcrash.ogg` | `alm_DrumCymbalCrash` | Drum Cymbal Crash | 4.5 s |
| `alm_windchimes.ogg` | `alm_WindChimes` | Wind Chimes | 3.5 s |
| `alm_alarmbeep.ogg` | `alm_AlarmBeep` | Alarm Beep | 1.5 s |
| `alm_carhorn.ogg` | `alm_CarHorn` | Klaxon | 0.6 s |
| `alm_music1.ogg` | `alm_Music1` | Musical1 | 1.4 s |
| `alm_music2.ogg` | `alm_Music2` | Musical2 | 2.7 s |
| `alm_pianomusic.ogg` | `alm_PianoMusic` | Piano Music | 3.2 s |
| `alm_partyhorn.ogg` | `alm_PartyHorn` | Party Horn | 2.4 s |
| `alm_ringtone.ogg` | `alm_RingTone` | Ring Tone | 2.1 s |
| `alm_birdcall.ogg` | `alm_Birdcall` | Birdcall | 1.7 s |
| `alm_cockcrow.ogg` | `alm_CockCrow` | Cock | 3.0 s |
| `alm_cuckoo.ogg` | `alm_Cuckoo` | Cuckoo | 3.5 s |
| `alm_fanfare.ogg` | `alm_Fanfare` | Victory Trumpets | 8.1 s |
| `alm_music3.ogg` | `alm_Music3` | Musical3 | 0.7 s |
| `alm_percussion.ogg` | `alm_Percussion` | Percussion Instrument | 3.5 s |
| `alm_satellite.ogg` | `alm_Satellite` | Satellite | 3.0 s |
| `alm_schoolbell.ogg` | `alm_SchoolBell` | School Bell | 3.7 s |
| `alm_victory.ogg` | `alm_Victory` | Triumph | 3.4 s |
| `alm_whistle.ogg` | `alm_Whistle` | Whistle | 0.5 s |
| `alm_windup.ogg` | `alm_WindUp` | Winding Up a Clock | 1.1 s |
| `bgm_ticking.ogg` | `bgm_Ticking` | Tic-tac | 0:09 |
| `bgm_fastticking.ogg` | `bgm_FastTicking` | Countdown | 0:26 |
| `bgm_windwithcrickets.ogg` | `bgm_WindWithCrickets` | Wind With Crickets | 2:00 |
| `bgm_classroom.ogg` | `bgm_Classroom` | Class Room | 3:54 |
| `bgm_wilderness.ogg` | `bgm_Wilderness` | Wilderness | 1:25 |
| `bgm_stream.ogg` | `bgm_Stream` | Stream | 1:24 |
| `bgm_oceanshore.ogg` | `bgm_OceanShore` | Ocean Shore | 1:28 |
| `bgm_rain.ogg` | `bgm_Rain` | Rain | 3:02 |
| `bgm_cofficeshop.ogg` | `bgm_CofficeShop` | Cafe | 5:22 |
| `bgm_fireburning.ogg` | `bgm_FireBurning` | Bonfire | 1:34 |
| `bgm_library.ogg` | `bgm_Library` | Library | 2:06 |
| `bgm_windthroughtrees.ogg` | `bgm_WindThroughTrees` | Wind | 0:24 |
| `bgm_frogs.ogg` | `bgm_Frogs` | Frogs At Night | 2:15 |
| `bgm_brownnoise.ogg` | `bgm_BrownNoise` | Brown Noise | 1:13 |
| `bgm_metronome.ogg` | `bgm_Metronome` | Metronome | 0:23 |

The official Focus To-Do audio remains the property of Focus To-Do. It is bundled here
for the user's personal, non-commercial use; to change a sound, replace the
corresponding `.ogg` file (mono 44.1 kHz Vorbis) and rebuild.

## 2. Classic calm recordings — `rain.ogg`, `ocean.ogg`, `brook.ogg`, `brown.ogg`

The four classical calm sounds below are excerpts from recordings the user picked.
They back the `rain`, `ocean`, `brook` and `brown` ids (the classic set kept for
compatibility with existing settings).

| File | App sound | Source | Excerpt |
| --- | --- | --- | --- |
| `rain.ogg` | Rain | *Rainstorm Sounds for Relaxing, Focus or Deep Sleep \| Nature White Noise \| 8 Hour Video* - Calm - <https://youtu.be/yIQd2Ya0Ziw> | 20:00-20:45 |
| `ocean.ogg` | Ocean Waves | *30 min relaxing ocean waves - high quality sound - no music - HD video of a beautiful misty beach* - Peaceful Scenes - <https://www.youtube.com/watch?v=E7qRkUYu580> | 05:00-05:45 |
| `brook.ogg` | Forest Brook | *Calm Forest Brook, Soothing Water Sounds, Birds for Sleep* - Forest365 - <https://www.youtube.com/watch?v=jtwb5k7OWGc> | 10:00-10:45 |
| `brown.ogg` | Brown Noise | *Smoothed Brown Noise* preview sample - Mind Amend - <https://www.mindamend.com/shop/ambient-soundscapes/smoothed-brown-noise-8-hours/> (`samples2/sample-Smoothed-Brown-Noise-8-hours.mp3`) | 00:05-00:50 |

Format: mono, 44.1 kHz, OGG Vorbis (`-q:a 4`, libvorbis), 45.0 s each.

At runtime `src/sound.rs` decodes each file, crossfades the last 4 seconds into the first 4 seconds
(equal-power) to produce a seamless 41-second loop, normalises it to the same RMS level as the
synthesised calm sounds and rounds off rare peaks with a soft limiter.

The recordings remain the property of their authors (Calm, Peaceful Scenes, Forest365, Mind Amend).
They are bundled for the user's personal, non-commercial use; to change a sound, replace the
corresponding `.ogg` file (mono 44.1 kHz Vorbis, at least ~20 s) and rebuild.

The other classic calm sounds (Singing Bowl, Dream Pad) and all six classic ringtones are
synthesised in Rust (`src/sound.rs`) and do not use any recording.
