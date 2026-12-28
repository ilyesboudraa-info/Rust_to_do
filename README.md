# Rust-To-Do

A clean Pomodoro timer and task manager desktop app written in **pure Rust** (no Electron, no web view), visually inspired by [Focus To Do](https://focustodo.cn).

The whole interface is drawn directly with [`eframe`/`egui`](https://github.com/emilk/egui) using the OpenGL (`glow`) backend and the Windows system font (Segoe UI). It builds to a single `.exe` with no bundled runtimes or web view; the optional helpers used to import your own sounds are downloaded on demand from their official sources.

![Rust-To-Do](screenshots/timer.png)

## Features

- **Pomodoro timer** with a circular progress ring, Focus / Short Break / Long Break modes, and round counter dots.
  - Start, Pause, Resume, Reset and Skip.
  - Auto-start breaks and/or auto-start focus (configurable).
  - Classic cycle: a long break after every *N* focus sessions.
  - Color-coded accent per mode (coral for focus, green for short break, blue for long break).
  - **Count-up focus**: an open-ended focus mode that counts up from `00:00` with no limit until you stop it — see [Fullscreen display & count-up](#fullscreen-display--count-up).
- **Minimal fullscreen display** — a true fullscreen view showing only the ring, the time and the current mode, with on-screen controls for the mode, its duration and countdown vs. count-up. Toggle it with the ⤢ button on the Timer card or `F`; leave it with `Esc` (or `F`).
  - **Six fullscreen styles** — *Classic* (the original ring and mode accent), *Calm* (warm paper, sage accent, thin ring), *Night* (midnight blue, soft digits, thin ring), *Minimal* (monochrome: just the time, the mode and a hairline progress line), *Flip* (black screen with two flip-clock cards for minutes and seconds, round white icon buttons) and *Time only* (black screen with nothing but the digits). Switch with the *Style · …* pill in fullscreen, the `T` key, or Settings → Appearance → *Fullscreen display*. Leave fullscreen with `Esc` or `F`, or with the *Exit fullscreen* pill / ✕ button. See [Fullscreen styles](#fullscreen-styles).
  - **Controls hide themselves while a session runs** — in every style, including *Classic* and *Flip*, the buttons and top pills fade out after 2.4 s and come back when you move the mouse, click, or reach the top / bottom edge of the screen. Can be turned off with *Settings → Appearance → Hide controls while running*.
- **Tasks** with pomodoro estimates and progress pips.
  - Add tasks (Enter or the Add button), set an estimate of 1–12 pomodoros.
  - Mark tasks as completed (linked to today's "tasks done" statistic), delete them, or clear all completed tasks.
  - Pick one task as the active **Focus** task; finishing a focus session credits it with one pomodoro.
- **Statistics**
  - Focus time today, daily goal progress, weekly total and current streak.
  - A 7-day focus-minutes bar chart with hover tooltips.
- **Settings**
  - Focus length (1–180 min, default 25), short break (1–30 min), long break (1–60 min), long-break interval (2–8 rounds), daily goal (1–16 sessions), and the *Count up focus* switch.
  - Behavior toggles, Light/Dark theme switch, a **Fullscreen display** style picker (Classic / Calm / Night / Minimal / Flip / Time only, in a 2 × 3 grid), a *Hide controls while running* switch (auto-hide the fullscreen buttons during sessions), and a two-step "Reset all data" action (imported sounds are kept unless you tick *Also delete my imported sounds*).
  - Sound controls: ringtone and calm-sound pickers with instant previews, volume, and auto-play during focus.
- **Ringtones & calm sounds**
  - **Real Focus To-Do sounds**: all 27 ringtones (Timer, Bell1, Bell2, Beeps, Bicycle Bell, Klaxon, Victory Trumpets, …) and all 15 calm loops (Tic-tac, Countdown, Cafe, Rain, Bonfire, Library, Metronome, …) from the official Focus To-Do app, embedded in the exe as OGG Vorbis with the official names, order and ids (`alm_*`, `bgm_*`). Each ringtone is previewable with *Listen*, each calm loop with *Play* / *Stop*.
  - **Rust-To-Do classics**: six synthesised ringtones (Chime, Classic Bell, Digital Beep, Marimba, Harp, Gong) and six calm loops (Rain, Ocean Waves, Forest Brook and Brown Noise excerpts of real recordings, plus Singing Bowl and Dream Pad synthesised), kept with their original ids.
  - A quick **Calm** pill on the Timer page, optional auto-play (the selected calm sound starts with each focus session and stops when it is paused, reset, skipped or finished) and a volume slider (0–100 %). See [Sounds](#sounds) for details.
- **Your own ringtones & calm sounds**
  - Settings → Sound → *Add ringtone* or *Add calm sound* imports an excerpt from a **local audio/video file** or a **YouTube link** (no Spotify account or third-party sign-in).
  - Ringtone excerpts must last 1–15 seconds, calm sounds 10–120 seconds; invalid ranges are flagged and blocked before anything is downloaded.
  - Imported sounds appear as extra cards next to the built-in ones (preview, rename, remove) and can be selected like any other sound.
- **Groups** (unofficial Focus To-Do integration)
  - Sign in with an existing Focus To-Do account, then join real groups by invite code or pick from server-recommended public groups (up to 3 groups per account, the service's limit).
  - See each group's members and a live leaderboard ranked by this week's / today's focus time, with "focusing now" presence, your own highlighted row and the time since each member last focused.
  - Display name is prefilled with **Rust-To-Do**; nothing is renamed until you click *Save name*.
  - Completed focus sessions are uploaded as your focus score (with automatic retry when offline), so your progress appears on the real leaderboards.
  - **Group discussion (chat)**: read and post messages in the discussion of each group you have joined, reply to members' messages in threads, and see new messages arrive automatically while the group is open.
  - See [Focus To-Do groups (unofficial)](#focus-to-do-groups-unofficial) for how it works and what is stored.
- **Light & dark themes** with hand-tuned palettes, smooth hover/selection animations, and a custom-drawn tomato logo and app icon.
- **Notifications**: an in-app toast, a ringtone of your choice and a taskbar attention request when a session ends.
- **Persistence**: tasks, statistics, settings and sign-in tokens are saved automatically (debounced, 450 ms) to
  `%APPDATA%\Rust-To-Do\state.json`, and restored on the next launch.
- **Fits a 1080p display at 150% scaling** (1280×720 logical): default window 1040×624, resizable down to 920×580.

## Controls

| Action | Shortcut / control |
| --- | --- |
| Start / Pause timer | `Space` or the big button (on the Timer page) |
| Reset timer (Stop & save in count-up focus) | `R` |
| Skip session | `S` |
| Fullscreen display (from the Timer page) | `F` or the ⤢ button next to **Calm** |
| Leave fullscreen display | `Esc` or `F` (always), the *Exit fullscreen* pill, or the round ✕ button in the *Flip* style. If the controls have faded out, move the mouse or click once to bring them back. |
| Bring back hidden fullscreen controls | Move the mouse, click anywhere, or reach the top / bottom edge of the screen (the first click only reveals the controls) |
| Cycle fullscreen style (in fullscreen) | `T`, the *Style · …* pill in the top-right corner, or Settings → Appearance → *Fullscreen display* |
| Switch pages | `1` Timer · `2` Tasks · `3` Groups · `4` Statistics · `5` Settings |
| Add task | Type in the task box and press `Enter` |
| Toggle theme | "Dark mode" / "Light mode" button in the sidebar, or Settings → Appearance |
| Calm sound (Timer page) | Click the **Calm** pill in the top-right of the timer card to play / stop the selected calm sound |
| Send a chat message | Type in the discussion box and press `Enter` (`Shift+Enter` adds a new line) |
| Reply to a chat message | Click a member's message bubble, then send your answer (✕ on the *Replying to…* banner cancels) |

Shortcuts are ignored while a text box has keyboard focus. Inside the fullscreen display only `Space`, `R`, `S`, `T` and the exit keys apply.

## Project layout

```
focus-todo/
├─ Cargo.toml
├─ Rust-To-Do.exe         # ready-to-run release build (copy of target/release/rust-to-do.exe)
├─ assets/
│  └─ sounds/             # embedded OGG Vorbis sounds + sources (classic excerpts in sounds/, official Focus To-Do audio in sounds/focustodo/)
├─ src/
│  ├─ main.rs             # entry point, window options
│  ├─ app.rs              # app state, timer engine, task/settings actions, shortcuts, icon
│  ├─ model.rs            # data model, JSON persistence, date helpers
│  ├─ focus_api.rs        # HTTPS client for the Focus To-Do endpoints (login, groups, scores, chat)
│  ├─ group.rs            # Groups runtime: actions, background results, chat sync, leaderboard math
│  ├─ sound.rs            # sound catalog (official Focus To-Do + classics), synthesis, OGG playback engine
│  ├─ library.rs          # user sound library: ids, names, limits, validation, library.json
│  ├─ import.rs           # custom-sound importer runtime: URL validation, probe, download, clip, add
│  ├─ tools.rs            # helper tool detection, pinned downloads, SHA-256 check, archive extraction
│  ├─ theme.rs            # palettes (light/dark), typography, egui style setup
│  ├─ icons.rs            # vector icons and tomato logo painted with the painter
│  └─ views/
│     ├─ mod.rs           # shared layout/painting helpers (cards, stepper, toggle, …)
│     ├─ add_sound.rs     # Add-sound, tools download, rename and delete dialogs
│     ├─ timer.rs         # Timer page
│     ├─ fullscreen.rs    # Minimal fullscreen display (6 styles: Classic, Calm, Night, Minimal, Flip, Time only)
│     ├─ tasks.rs         # Tasks page
│     ├─ group.rs         # Groups page (sign-in, account, join, recommendations, leaderboard, chat)
│     ├─ stats.rs         # Statistics page
│     ├─ settings.rs      # Settings page
│     ├─ sidebar.rs       # navigation sidebar, brand, today summary, theme switch
│     └─ toast.rs         # in-app notification toast
└─ target/release/rust-to-do.exe
```

## Building and running

Requirements: Rust (edition 2024, e.g. 1.85+; built with 1.101.0) with the `x86_64-pc-windows-gnu` toolchain, and `cargo` on `PATH`.

```powershell
# Run the prebuilt binary
.\focus-todo\Rust-To-Do.exe

# Or build and run from source
cd focus-todo
cargo run --release

# Just build
cargo build --release      # -> target\release\rust-to-do.exe
```

On this machine Rust was installed with `--no-modify-path`, so in a fresh PowerShell session prepend Cargo to `PATH` first:

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
```

Dependencies: `eframe 0.38` (egui, `glow` + `default_fonts` features), `chrono 0.4` (clock), `serde` + `serde_json` (persistence), `ureq 2.12` with `native-tls` (HTTPS using the Windows trust store), `base64 0.22`, `rodio 0.20` with default features disabled and only the `vorbis` feature enabled (audio output via `cpal 0.15`; the pure-Rust `lewton` decoder plays the embedded calm-sound recordings and your imported OGG clips), `rfd 0.15` (native file picker), `sha2 0.10` (SHA-256 verification of downloaded tools), `zip 2` (extracting the FFmpeg and Deno archives).

## Sounds

Settings → Sound shows two groups per kind: **Focus To-Do official sounds** (the real sounds of the Focus To-Do app) and **Rust-To-Do classics & imported** (the original Rust-To-Do sounds plus anything you imported). Every built-in sound is part of the executable — either synthesised on first use or decoded from an embedded OGG Vorbis file — and cached in memory after its first use. Playback uses the system's default audio output through `rodio`/`cpal`, with the pure-Rust `lewton` decoder for the OGG Vorbis files. See [`assets/sounds/README.md`](assets/sounds/README.md) for all sources.

### Official Focus To-Do sounds

These are the actual audio files shipped in Focus To-Do's official Chrome extension (version 7.2.0, `WebContent/audio/`), converted to mono 44.1 kHz OGG Vorbis and embedded under `assets/sounds/focustodo/`. They keep the official app's order, English names and keys: `alm_*` for ringtones, `bgm_*` for calm loops (the ids are stored lower-case, e.g. `alm_timer`, `bgm_rain`).

**Focus To-Do ringtones** (27) — play once in full, like in the official app:

| Name | Id / source file | Clip |
| --- | --- | --- |
| Timer | `alm_timer` | 4.7 s |
| Bell1 | `alm_bell1` | 1.2 s |
| Bell2 | `alm_bell2` | 1.4 s |
| Beeps | `alm_beeps` | 1.3 s |
| Bicycle Bell | `alm_bicyclebell` | 5.6 s |
| Toy Noisemaker Honk | `alm_toynoisemakerhonk` | 1.2 s |
| Clown Horn | `alm_clownhorn` | 2.4 s |
| Drum Cymbal Crash | `alm_drumcymbalcrash` | 4.5 s |
| Wind Chimes | `alm_windchimes` | 3.5 s |
| Alarm Beep | `alm_alarmbeep` | 1.5 s |
| Klaxon | `alm_carhorn` | 0.6 s |
| Musical1 | `alm_music1` | 1.4 s |
| Musical2 | `alm_music2` | 2.7 s |
| Piano Music | `alm_pianomusic` | 3.2 s |
| Party Horn | `alm_partyhorn` | 2.4 s |
| Ring Tone | `alm_ringtone` | 2.1 s |
| Birdcall | `alm_birdcall` | 1.7 s |
| Cock | `alm_cockcrow` | 3.0 s |
| Cuckoo | `alm_cuckoo` | 3.5 s |
| Victory Trumpets | `alm_fanfare` | 8.1 s |
| Musical3 | `alm_music3` | 0.7 s |
| Percussion Instrument | `alm_percussion` | 3.5 s |
| Satellite | `alm_satellite` | 3.0 s |
| School Bell | `alm_schoolbell` | 3.7 s |
| Triumph | `alm_victory` | 3.4 s |
| Whistle | `alm_whistle` | 0.5 s |
| Winding Up a Clock | `alm_windup` | 1.1 s |

At load time each official ringtone is decoded, peak-matched to the classic ringtones (0.82 full scale), and given a 3 ms fade-in and 20 ms fade-out so the edges never click. *None* (`alm_None`) is a "no sound" choice rather than a sound, so it has no card: turn off *Sound alerts* instead.

**Focus To-Do calm loops** (15) — loop until stopped:

| Name | Id / source file | Loop length |
| --- | --- | --- |
| Tic-tac | `bgm_ticking` | 0:09 |
| Countdown | `bgm_fastticking` | 0:26 |
| Wind With Crickets | `bgm_windwithcrickets` | 2:00 |
| Class Room | `bgm_classroom` | 3:54 |
| Wilderness | `bgm_wilderness` | 1:25 |
| Stream | `bgm_stream` | 1:24 |
| Ocean Shore | `bgm_oceanshore` | 1:28 |
| Rain | `bgm_rain` | 3:02 |
| Cafe | `bgm_cofficeshop` | 5:22 |
| Bonfire | `bgm_fireburning` | 1:34 |
| Library | `bgm_library` | 2:06 |
| Wind | `bgm_windthroughtrees` | 0:24 |
| Frogs At Night | `bgm_frogs` | 2:15 |
| Brown Noise | `bgm_brownnoise` | 1:13 |
| Metronome | `bgm_metronome` | 0:23 |

Like the official app, each calm loop repeats from its first sample. Most of the files already loop cleanly; for the few ambience tracks whose loop point jumps by more than a normal sample step, Rust-To-Do blends the last 0.25 s into the opening (equal-power crossfade) to remove the click. All of them are level-matched to the classic calm sounds. *None* (`bgm_Mute`) is a "mute" choice rather than a sound, so it has no card: use the **Calm** pill / *Stop* instead. The extension's task-completion chime (`Complete.m4a`), notification (`Notification.m4a`) and volume-preview beep (`VolumeTip.wav`) are not used by Rust-To-Do and are not bundled.

### Rust-To-Do classics

The classic six ringtones, plus the Singing Bowl and Dream Pad calm loops, are synthesised in pure Rust the first time they are played and then cached in memory. Rain, Ocean Waves, Forest Brook and Brown Noise are **real recordings** embedded in the executable as 45-second OGG Vorbis excerpts (`assets/sounds/`): at first use each one is decoded, its last 4 seconds are crossfaded into its opening to make a seamless 41-second loop, and it is level-matched with the other calm sounds.

**Classic ringtones** — played when a session ends (Settings → Sound → *Sound alerts*):

| Ringtone | Character |
| --- | --- |
| Chime *(default)* | Gentle three-note bell arpeggio |
| Classic Bell | Bright classic alarm-clock bell, four quick strikes |
| Digital Beep | Crisp triple-beep watch alarm |
| Marimba | Warm wooden mallet notes |
| Harp | Sparkling plucked harp glissando into a C major chord |
| Gong | Deep, slowly blooming gong |

**Classic calm sounds** — seamless loops for concentration:

| Calm sound | Character | Source |
| --- | --- | --- |
| Rain *(default)* | Rainstorm with soft scattered drops to mask distractions | Recording: *Rainstorm Sounds for Relaxing, Focus or Deep Sleep* — Calm ([YouTube](https://youtu.be/yIQd2Ya0Ziw)), excerpt at 20:00 |
| Ocean Waves | Slow real waves rolling onto a shore | Recording: *30 min relaxing ocean waves* — Peaceful Scenes ([YouTube](https://www.youtube.com/watch?v=E7qRkUYu580)), excerpt at 05:00 |
| Forest Brook | Babbling forest stream with real birdsong | Recording: *Calm Forest Brook, Soothing Water Sounds, Birds for Sleep* — Forest365 ([YouTube](https://www.youtube.com/watch?v=jtwb5k7OWGc)), excerpt at 10:00 |
| Singing Bowl | Warm, slowly beating singing bowl | Synthesised in Rust |
| Dream Pad | Evolving ambient chord pad | Synthesised in Rust |
| Brown Noise | Smoothed brown noise | Recording: *Smoothed Brown Noise* preview — Mind Amend ([mindamend.com](https://www.mindamend.com/shop/ambient-soundscapes/smoothed-brown-noise-8-hours/)), excerpt at 00:05 |

The official Focus To-Do sounds remain the property of their creators (Focus To-Do); the four classic recordings belong to their respective creators (Calm, Peaceful Scenes, Forest365, Mind Amend). Both sets are bundled here for the user's personal, non-commercial listening; replace the files under `assets/sounds/` if you want different sources.

- **Listening from Settings → Sound**: press *Listen* on a ringtone to preview it (the previewed ringtone becomes the selected one). Click a calm-sound card, or its *Play* button, to loop it; press *Stop* to end it. Calm sounds keep looping until stopped.
- **Quick control on the Timer page**: the **Calm** pill in the top-right corner of the timer card plays / stops the selected calm sound and shows an animated equalizer with the sound's name while it is looping.
- **During focus**: turn on *Calm sound during focus* to start the selected calm sound with every focus session. It stops automatically when the session finishes, is paused, reset or skipped, or when you switch modes. A calm sound you start by hand behaves like a radio and keeps playing until you press *Stop*.
- **Ringtone + calm together**: a session-end ringtone is mixed on top of anything still playing, so a manually started calm loop never hides the alert (the auto-played one has already stopped by then).
- **Volume**: 0–100 % (default 70 %), applied live to both the ringtone and the calm sound.
- If Windows reports no audio output device, playback is skipped and Settings → Sound shows a small notice instead; everything else keeps working.

### Your own ringtones & calm sounds

Settings → Sound has a **+ Add ringtone** and a **+ Add calm sound** button under the built-in grids. Both open the same dialog:

- **Kind**: Ringtone or Calm sound (prefilled by the button you clicked).
- **Source**: a **YouTube link** or a **local audio/video file** — there is no Spotify integration and no third-party account to create.
- **Start / End** (`mm:ss`): the excerpt to keep. Click *Add* and the clip is trimmed, converted and added to your library, then selected as the current ringtone / calm sound.

**Limits and checks**

| Kind | Allowed excerpt | Applied when played |
| --- | --- | --- |
| Ringtone | 1 to 15 seconds | 0.8 s fade-out, peak-matched with the built-in ringtones |
| Calm sound | 10 seconds to 2 minutes | Up to 3 s crossfade at the loop seam |

- Start must be before End, and End must be within the source duration. Invalid or out-of-range values are flagged in the dialog and blocked before anything is downloaded or cut.
- For a YouTube link, yt-dlp reads the title and duration first (the link is validated as a YouTube URL), the name and End are prefilled, and only then is the excerpt downloaded. For a local file, FFprobe reads the duration and file name; MP3, WAV, FLAC, M4A, OGG, MP4, WebM, MKV and most other formats FFmpeg understands work.
- Both sources end up as the same portable format: mono 44.1 kHz OGG Vorbis, stored as `custom_<slug>.ogg`. Imported sounds get stable ids of the form `custom:<slug>`; the classic built-in ids (`chime`, `bell`, `digital`, `marimba`, `harp`, `gong`, `rain`, `ocean`, `brook`, `bowl`, `pad`, `brown`) and the official Focus To-Do ids (`alm_*`, `bgm_*`) never change.
- The dialog reminds you: *Only import audio you own or have permission to use.*

**Managing imported sounds**

- Imported sounds appear as extra cards in the grid. Select or preview them like the built-ins; click the pencil icon to rename, the bin icon to remove (with a confirmation).
- Removing the sound currently in use falls back to the built-in default (Chime for ringtones, Rain for calm sounds). The confirmation tells you when this will happen.
- *Reset all data* keeps imported sounds by default; tick **Also delete my imported sounds** in the confirmation to remove them and their audio files too.

**Import tools, downloaded on demand**

Importing needs three free helper tools. They are **not bundled** in `Rust-To-Do.exe`; the app looks for them in `%APPDATA%\Rust-To-Do\tools\` first and then on your `PATH` (so an existing install is reused). When a tool is missing, the dialog explains what is needed, lists the official sources and sizes, and asks before downloading anything:

| Tool | Pinned version | Used for | Official source |
| --- | --- | --- | --- |
| yt-dlp | 2026.12.12 | Reading YouTube links and downloading the requested excerpt | github.com/yt-dlp/yt-dlp |
| FFmpeg essentials (`ffmpeg.exe` + `ffprobe.exe`) | 9.1 | Probing durations, cutting the excerpt, converting to OGG Vorbis | gyan.dev/ffmpeg/builds |
| Deno | 2.9.10 | JavaScript runtime yt-dlp uses to solve YouTube's player scripts | github.com/denoland/deno |

- Each download uses a pinned official URL, version and expected size from `src/tools.rs`; the file is streamed to `tools\<name>.part` with progress and a *Cancel* button, checked against its pinned **SHA-256** hash, then installed (archives are unpacked and only the needed `.exe` files are kept). Anything that fails or is cancelled is discarded.
- Installed tools are recorded in `%APPDATA%\Rust-To-Do\tools\tools.json` (version, URL, SHA-256, date).
- Settings → Sound → **Import tools** shows their status; its button reads *Install tools…* or *Update tools…* and re-downloads everything to refresh the pinned versions.
- Helper processes run hidden (no console windows), have timeouts, and their whole process tree is killed when you cancel. Scratch files under `%APPDATA%\Rust-To-Do\tmp\` are cleaned up at the next start.
- A local file import only needs FFmpeg and FFprobe; YouTube links additionally need yt-dlp and Deno. Downloading the tools writes only into the app-data folder — your permissions, browser and system settings are not touched.

## Fullscreen display & count-up

The ⤢ button in the top-right of the timer card (or `F` on the Timer page) switches the window to a **minimal fullscreen display** showing only the ring, the time left (or elapsed) and the current mode. The sidebar and every other card are hidden; `Esc` (or `F`, or the *Exit fullscreen* pill) returns to the normal window. If the window leaves fullscreen from outside (for example the Windows `F11` shortcut), the app follows it back to the normal view.

- **Leaving fullscreen**: `Esc` and `F` always work, in every style, even while the controls are hidden. With the mouse, move the mouse or click once (or bring the pointer to the top / bottom edge of the screen) to bring the controls back, then click the **Exit fullscreen** pill in the top-right corner — in the *Flip* style there is also a round white **✕** button in the bottom row. When the controls are hidden, the first click only reveals them; it never presses the button that was under the pointer.
- **While a session runs** the ring, the time and the mode stay on screen; in *Flip* only the two flip cards remain, and in *Time only* only the digits. The status line (end time, or "Counting up · no limit · N min so far"), Start/Pause, Reset/Stop, Skip, the key hints and the top pills fade out and come back on demand — see *Auto-hide controls* below.
- **Auto-hide controls**: in all six styles (Classic included), while a session is **running or paused**, the controls stay fully visible for 2.4 s after the last pointer activity, then fade out in 0.55 s. They reappear as soon as the mouse moves, the screen is clicked, or the pointer rests in the thin top (64 px) or bottom (36 px) edge strip — resting on a button is not enough, so the overlay still hides after you click Start. Hidden buttons are not interactive: the click that wakes the overlay only reveals it, and the buttons work normally from the next moment. The keyboard never depends on the overlay: `Space`, `R`, `S`, `T` and `Esc` / `F` work at all times. Turn this off with **Settings → Appearance → Hide controls while running**; the controls then stay visible during sessions in every style (including *Time only*).
- **While idle** the display also lets you set things up before starting (the controls and setup rows are always shown):
  - **Mode**: Focus, Short Break or Long Break.
  - **Duration**: a minute stepper (up to 180 min for Focus, 30 for Short Break, 60 for Long Break) and quick presets (15/25/45/60/90 min for Focus, 3/5/10/15 for Short Break, 10/15/20/30 for Long Break). These are the same values as Settings → Timer and are saved immediately.
  - **Countdown / Count up**: for Focus, choose *Count down* (finite, e.g. 25 min) or **Count up ∞** — an open-ended session that starts at `00:00` and counts up with no limit until you stop it. Breaks always count down.
- **Count up sessions** never finish on their own: the ring shows a slowly orbiting arc instead of a depleting countdown (in *Minimal*, a short segment drifts slowly along the progress line), and the display shows how long you have been focusing. `Space` pauses/resumes, `R` (or the Stop button) **stops and saves** the session: the whole minutes focused are added to today's statistics, your Focus To-Do group score and the active task, then the app moves on to the break you earned (long break every *N* sessions, auto-starting it if *Auto-start breaks* is on). Stopping with less than one full minute simply resets without crediting anything.
- **Count-up focus in the normal window**: turn on *Settings → Timer → Count up focus* (or pick *Count up ∞* in the fullscreen display). The Timer page then behaves the same way: the Focus ring shows the orbiting arc, the caption reads "FOCUS · COUNT UP", and the reset button becomes **Stop & save**. Switching to another mode, skipping, or closing the app mid-session saves the full minutes focused so far first (with `R` / *Stop & save* the earned break then starts). Turning the setting off leaves a session that is already running untouched; it applies to the next fresh Focus timer.
- **Timer, groups and calm sound keep working in fullscreen**: the calm sound still auto-plays while focusing, and your "Focusing now" presence and group score are still updated.
- **Keys in fullscreen**: `Space` start/pause · `R` reset / stop & save · `S` skip · `T` cycle style · `Esc` or `F` exit. They all work even while the controls are hidden.

### Fullscreen styles

The fullscreen display comes in six styles, all built from the same spare layout (time, mode, status, controls) so the timer stays the only thing in focus:

| Style | Look | Best for |
| --- | --- | --- |
| **Classic** *(default)* | The original thick ring with a soft halo and the mode accent (coral / green / blue). Follows the Light or Dark theme. | The familiar Rust-To-Do look. |
| **Calm** | Warm paper gradient, deep slate text, sage-green accent, a thin quiet ring with no glow, light digits. Independent of the Light/Dark theme. | Long, restful focus sessions; daytime. |
| **Night** | Midnight-blue gradient, soft moonlit digits, moonlit-blue accent, thin ring, no glow, muted blue Start button. Independent of the Light/Dark theme. | Evening and low-light sessions. |
| **Minimal** | Monochrome, adapted to the Light/Dark theme: no ring at all — just the time, the mode caption and a hairline progress line (it fills as time passes in a countdown; a short segment drifts along it while counting up). | The quietest option: nothing but the numbers. |
| **Flip** | Pure black screen with two dark rounded **flip-clock cards** — one for the minutes (hours included from 60 min on, e.g. `1:30`) and one for the seconds — big bold grey digits, a thin black seam through the middle of each card, and a small mode caption above. The controls are round white buttons with dark icons: reset (or stop & save while counting up), play / pause (larger), skip, and **✕** to leave fullscreen. While a session is active, the caption, buttons and top pills fade out like in every other style, leaving only the two cards; move the mouse to bring them back. While idle, the mode / duration / countdown setup rows use the same black-and-grey monochrome look. | A clock-like, distraction-free screen like a classic flip timer. |
| **Time only** | Pure black screen, nothing but the time in large light digits while a session is running or paused. The controls follow the same auto-hide as every other style: after 2.4 s they fade out, and they come back for a few seconds when you move the mouse, click, or reach the top / bottom edge (*Style* and *Exit fullscreen* pills, status line, reset / play / skip and the key hints). When idle the setup rows and the Start button are shown so you can configure and start. | Maximum calm: only the countdown on screen. |

- **Switching**: click the **Style · \<name\>** pill next to *Exit fullscreen* (cycles Classic → Calm → Night → Minimal → Flip → Time only → Classic), press `T` in fullscreen, or open **Settings → Appearance → Fullscreen display** and pick a style directly in the 2 × 3 grid. The choice applies immediately, also to the idle setup rows (mode chips, duration stepper, presets, countdown / count up), and is saved in `state.json`.
- **Leaving fullscreen**: `Esc` or `F` at any time (these keys never depend on the style, the overlay or the mouse), the *Exit fullscreen* pill in the top-right corner, or the round **✕** button of the *Flip* style. If the controls have faded out, move the mouse or click once to bring them back; the first click only reveals them. *Exit fullscreen* is also shown while idle in every style.
- **Auto-hide applies to all six styles**: while a session runs or is paused, the controls fade after 2.4 s without pointer activity and return on mouse movement, click, or when the pointer reaches the top / bottom edge. The first click on hidden controls only reveals them. It can be switched off in **Settings → Appearance → Hide controls while running**.
- The default is **Classic**, so existing setups look exactly as before; older state files without a `fullscreen_style` field load as Classic.

## Focus To-Do groups (unofficial)

The **Groups** page connects to the same web API the official Focus To-Do browser extension uses
(`https://www.focustodo.net/`, with `https://app.hk1.focustodo.net/` as a fallback). This integration is
**unofficial** and not affiliated with Focus To-Do; the endpoints may change or stop working at any time.

- **Sign in** with your existing Focus To-Do email and password. The password is sent only to Focus To-Do to
  obtain a session and is **never written to disk**. The app stores only the server-issued session tokens
  (`acct`, `pid`, `uid`, base64 `name`, `jsession`, the account email, a client id and any not-yet-uploaded
  focus seconds) plus the selected group id.
- **Join groups** by invite code (e.g. `SSZ5C`). When you are signed in, the page also suggests public groups
  from Focus To-Do's public list; you can join them with one click or shuffle for others. Focus To-Do allows an
  account to be in at most 3 groups at once.
- **Display name**: the name field is prefilled with `Rust-To-Do`; click *Save name* to apply it to your
  Focus To-Do account (nothing is renamed silently). The same name appears on the leaderboards.
- **Leaderboard**: each group shows its members, ranked by week score then today's score.
  - *Today* and *This week* are counted from the scores members publish to Focus To-Do: a member's score only
    counts for today if their last update was today, and only for the week if it was within the current
    Monday-based week. Values without a timestamp are shown as published.
  - "Focusing now" is shown for members whose published focus end time is still in the future; your own row
    uses your local timer instead.
  - The leaderboard refreshes every 30 seconds while you are focusing, otherwise every minute.
- **Score sync**: when a Focus session finishes, its seconds are queued and uploaded as your focus score
  (together with the Focus time already accumulated locally for today and this week). Failed uploads are
  retried automatically while the app is running; the queue is saved so it survives restarts. Signing out
  uploads your current focus state before clearing the session.
- **Discussion (group chat)**: under the leaderboard, each group you have joined has a *Discussion* card that
  reads and posts in that group's real Focus To-Do discussion, using the same endpoints as the official client
  (`GET`/`POST v62/group/message`).
  - Messages from the last 14 days are grouped into threads exactly like the official client: top-level
    messages are shown oldest to newest (newest just above the message box, the 40 most recent threads), and
    answers are nested under the message they reply to. Member names are decoded from Focus To-Do's base64
    tokens; your own messages carry a **YOU** pill and use the Focus mode accent colour.
  - **Write** in the box at the bottom (up to 500 characters) and press `Enter` or *Send*; `Shift+Enter` adds
    a new line.
  - **Reply**: click a member's message bubble (own messages cannot be replied to, as in the official client).
    A *Replying to …* banner appears above the box; your answer is attached to the same thread. The ✕ on the
    banner cancels the reply.
  - The card refreshes automatically while the group is open (every 12 seconds, plus right after sending),
    has a *Refresh* button, and keeps the last loaded messages on screen with an inline notice if a
    refresh fails. If Focus To-Do rejects a message, your text is put back in the box so nothing is lost.
  - Messages are stored only on Focus To-Do's servers — nothing from the discussion is written to this app's
    state file — and they are visible to every member of the group. Be kind: only you can post as your account.
- Network and authentication failures are shown as in-app notices. If Focus To-Do reports an expired session,
  sign out and sign in again.

![Groups page](screenshots/groups.png)

## Data

- State file: `%APPDATA%\Rust-To-Do\state.json` (pretty-printed JSON; delete the folder or use *Settings → Reset all data* to start fresh).
- *Reset all data* clears tasks, statistics and settings but keeps you signed in to Groups; use *Sign out* on the Groups page to remove the stored Focus To-Do session. Your imported sounds are kept too unless you tick **Also delete my imported sounds** in the confirmation.
- Timer runtime is intentionally not persisted — the app always starts on a fresh Focus timer with the saved durations and count-up preference (`count_up_focus` in `settings`).
- The fullscreen style is stored as `fullscreen_style` in `settings` (`"classic"`, `"calm"`, `"night"`, `"minimal"`, `"flip"` or `"timeonly"`); unknown or missing values fall back to `"classic"`.
- Auto-hiding the fullscreen controls during sessions is stored as `fullscreen_autohide` in `settings` (`true` by default); older state files without the field load with auto-hide on.
- Nothing from the group discussion is persisted locally: messages are fetched from Focus To-Do each time a group is opened and kept only in memory while it is on screen.
- Sound settings (ringtone, calm sound, volume, auto-play) are stored with the other settings in `state.json`; older state files without them load with the defaults (Chime, Rain, 70 %, auto-play off). The classic ringtones and the two synthesised calm loops are generated in memory at first use; the four classic recorded calm loops and all 42 official Focus To-Do sounds are decoded from the OGG files embedded in the executable. Nothing is written to disk for the built-in sounds. The built-in catalog is 33 ringtones (`chime` … `gong`, then `alm_*`) and 21 calm loops (`rain` … `brown`, then `bgm_*`).
- Imported sounds live in `%APPDATA%\Rust-To-Do\sounds\`:
  - `custom_<slug>.ogg` — the audio clips (mono 44.1 kHz OGG Vorbis);
  - `library.json` — the library index: id, name, kind, file name, duration, crossfade, clip range, source (file or YouTube link) and creation date.
  - Selections in `state.json` refer to them by id (`custom:<slug>`). A missing or damaged library is harmless: unknown ids are repaired to the built-in defaults at startup.
- Import tools live in `%APPDATA%\Rust-To-Do\tools\` (`yt-dlp.exe`, `ffmpeg.exe`, `ffprobe.exe`, `deno.exe`, `tools.json`); temporary downloads and scratch files go to `%APPDATA%\Rust-To-Do\tmp\`, which is cleaned at startup.
