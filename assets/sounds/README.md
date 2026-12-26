# Calm-sound recordings

The four calm sounds below are excerpts from recordings the user picked. They are embedded in
`Rust-To-Do.exe` (`include_bytes!` in `src/sound.rs`) and decoded with the pure-Rust `lewton`
OGG Vorbis decoder (the `vorbis` feature of `rodio`).

| File | App sound | Source | Excerpt |
| --- | --- | --- | --- |
| `rain.ogg` | Rain | *Rainstorm Sounds for Relaxing, Focus or Deep Sleep \| Nature White Noise \| 8 Hour Video* — Calm — <https://youtu.be/yIQd2Ya0Ziw> | 20:00–20:45 |
| `ocean.ogg` | Ocean Waves | *30 min relaxing ocean waves - high quality sound - no music - HD video of a beautiful misty beach* — Peaceful Scenes — <https://www.youtube.com/watch?v=E7qRkUYu580> | 05:00–05:45 |
| `brook.ogg` | Forest Brook | *Calm Forest Brook, Soothing Water Sounds, Birds for Sleep* — Forest365 — <https://www.youtube.com/watch?v=jtwb5k7OWGc> | 10:00–10:45 |
| `brown.ogg` | Brown Noise | *Smoothed Brown Noise* preview sample — Mind Amend — <https://www.mindamend.com/shop/ambient-soundscapes/smoothed-brown-noise-8-hours/> (`samples2/sample-Smoothed-Brown-Noise-8-hours.mp3`) | 00:05–00:50 |

Format: mono, 44.1 kHz, OGG Vorbis (`-q:a 4`, libvorbis), 45.0 s each.

At runtime `src/sound.rs` decodes each file, crossfades the last 4 seconds into the first 4 seconds
(equal-power) to produce a seamless 41-second loop, normalises it to the same RMS level as the
synthesised calm sounds and rounds off rare peaks with a soft limiter.

The recordings remain the property of their authors (Calm, Peaceful Scenes, Forest365, Mind Amend).
They are bundled for the user's personal, non-commercial use; to change a sound, replace the
corresponding `.ogg` file (mono 44.1 kHz Vorbis, at least ~20 s) and rebuild.

The other calm sounds (Singing Bowl, Dream Pad) and all six ringtones are synthesised in Rust and
do not use any recording.
