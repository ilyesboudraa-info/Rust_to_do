# Rust-To-Do 1.0

A clean Pomodoro timer and task manager desktop app written in **pure Rust** (no Electron, no web view), visually inspired by [Focus To Do](https://focustodo.cn).

The whole interface is drawn directly with [`eframe`/`egui`](https://github.com/emilk/egui) using the OpenGL (`glow`) backend and the Windows system font (Segoe UI). It builds to a single `.exe` with no bundled runtimes or web view; the optional helpers used to import your own sounds are downloaded on demand from their official sources.

![Rust-To-Do](screenshots/timer.png)

## Features

- **Pomodoro timer** with a circular progress ring, Focus / Short Break / Long Break modes, and round counter dots.
  - Start, Pause, Resume, Reset and Skip.
  - Auto-start breaks and/or auto-start focus (configurable).
  - Classic cycle: a long break after every *N* focus sessions.
  - Color-coded accent per mode (coral for focus, green for short break, blue for long break).
- **Tasks** with pomodoro estimates and progress pips.
  - Add tasks (Enter or the Add button), set an estimate of 1–12 pomodoros.
  - Mark tasks as completed (linked to today's "tasks done" statistic), delete them, or clear all completed tasks.
  - Pick one task as the active **Focus** task; finishing a focus session credits it with one pomodoro.
- **Statistics**
  - Focus time today, daily goal progress, weekly total and current streak.
  - A 7-day focus-minutes bar chart with hover tooltips.
- **Settings**
  - Focus length (1–120 min), short break (1–30 min), long break (1–60 min), long-break interval (2–8 rounds), daily goal (1–16 sessions).
  - Behavior toggles, Light/Dark theme switch, and a two-step "Reset all data" action (imported sounds are kept unless you tick *Also delete my imported sounds*).
  - Sound controls: ringtone and calm-sound pickers with instant previews, volume, and auto-play during focus.
- **Ringtones & calm sounds**
  - Six session-end ringtones — Chime, Classic Bell, Digital Beep, Marimba, Harp and Gong — synthesised in pure Rust, each previewable with *Listen*.
  - Six looping calm sounds for concentration — Rain, Ocean Waves, Forest Brook and Brown Noise (excerpts of real recordings, embedded in the exe) plus Singing Bowl and Dream Pad (synthesised) — with *Play* / *Stop* and a quick **Calm** pill on the Timer page.
  - Optional auto-play: the selected calm sound starts with each focus session and stops when it is paused, reset, skipped or finished.
  - Volume slider (0–100 %). See [Sounds](#sounds) for details.
- **Your own ringtones & calm sounds**
  - Settings → Sound → *Add ringtone* or *Add calm sound* imports an excerpt from a **local audio/video file** or a **YouTube link** (no Spotify account or third-party sign-in).
  - Ringtone excerpts must last 1–15 seconds, calm sounds 10–120 seconds; invalid ranges are flagged and blocked before anything is downloaded.
  - Imported sounds appear as extra cards next to the built-in ones (preview, rename, remove) and can be selected like any other sound.
- **Groups** (unofficial Focus To-Do integration)
  - Sign in with an existing Focus To-Do account, then join real groups by invite code or pick from server-recommended public groups (up to 3 groups per account, the service's limit).
  - See each group's members and a live leaderboard ranked by this week's / today's focus time, with "focusing now" presence, your own highlighted row and the time since each member last focused.
  - Display name is prefilled with **Rust-To-Do**; nothing is renamed until you click *Save name*.
  - Completed focus sessions are uploaded as your focus score (with automatic retry when offline), so your progress appears on the real leaderboards.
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
| Reset timer | `R` |
| Skip session | `S` |
| Switch pages | `1` Timer · `2` Tasks · `3` Groups · `4` Statistics · `5` Settings |
| Add task | Type in the task box and press `Enter` |
| Toggle theme | "Dark mode" / "Light mode" button in the sidebar, or Settings → Appearance |
| Calm sound (Timer page) | Click the **Calm** pill in the top-right of the timer card to play / stop the selected calm sound |

Shortcuts are ignored while the task text box has keyboard focus.

## Project layout

```
focus-todo/
├─ Cargo.toml
├─ Rust-To-Do.exe         # ready-to-run release build (copy of target/release/rust-to-do.exe)
├─ assets/
│  └─ sounds/             # embedded calm-sound excerpts (rain, ocean, brook, brown) as OGG Vorbis + sources
├─ src/
│  ├─ main.rs             # entry point, window options
│  ├─ app.rs              # app state, timer engine, task/settings actions, shortcuts, icon
│  ├─ model.rs            # data model, JSON persistence, date helpers
│  ├─ focus_api.rs        # HTTPS client for the Focus To-Do endpoints (login, groups, scores)
│  ├─ group.rs            # Groups runtime: actions, background results, leaderboard math
│  ├─ sound.rs            # ringtone + bowl/pad synthesis, recorded calm loops, audio playback engine
│  ├─ library.rs          # user sound library: ids, names, limits, validation, library.json
│  ├─ import.rs           # custom-sound importer runtime: URL validation, probe, download, clip, add
│  ├─ tools.rs            # helper tool detection, pinned downloads, SHA-256 check, archive extraction
│  ├─ theme.rs            # palettes (light/dark), typography, egui style setup
│  ├─ icons.rs            # vector icons and tomato logo painted with the painter
│  └─ views/
│     ├─ mod.rs           # shared layout/painting helpers (cards, stepper, toggle, …)
│     ├─ add_sound.rs     # Add-sound, tools download, rename and delete dialogs
│     ├─ timer.rs         # Timer page
│     ├─ tasks.rs         # Tasks page
│     ├─ group.rs         # Groups page (sign-in, account, join, recommendations, leaderboard)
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

Every ringtone, plus the Singing Bowl and Dream Pad calm loops, is synthesised in pure Rust the first time it is played and then cached in memory. Rain, Ocean Waves, Forest Brook and Brown Noise are **real recordings** chosen by the user, embedded in the executable as 45-second OGG Vorbis excerpts (`assets/sounds/`): at first use each one is decoded, its last 4 seconds are crossfaded into its opening to make a seamless 41-second loop, and it is level-matched with the other calm sounds. Playback uses the system's default audio output through `rodio`/`cpal`. See [`assets/sounds/README.md`](assets/sounds/README.md) for the exact sources.

**Ringtones** — played when a session ends (Settings → Sound → *Sound alerts*):

| Ringtone | Character |
| --- | --- |
| Chime *(default)* | Gentle three-note bell arpeggio |
| Classic Bell | Bright classic alarm-clock bell, four quick strikes |
| Digital Beep | Crisp triple-beep watch alarm |
| Marimba | Warm wooden mallet notes |
| Harp | Sparkling plucked harp glissando into a C major chord |
| Gong | Deep, slowly blooming gong |

**Calm sounds** — seamless loops for concentration:

| Calm sound | Character | Source |
| --- | --- | --- |
| Rain *(default)* | Rainstorm with soft scattered drops to mask distractions | Recording: *Rainstorm Sounds for Relaxing, Focus or Deep Sleep* — Calm ([YouTube](https://youtu.be/yIQd2Ya0Ziw)), excerpt at 20:00 |
| Ocean Waves | Slow real waves rolling onto a shore | Recording: *30 min relaxing ocean waves* — Peaceful Scenes ([YouTube](https://www.youtube.com/watch?v=E7qRkUYu580)), excerpt at 05:00 |
| Forest Brook | Babbling forest stream with real birdsong | Recording: *Calm Forest Brook, Soothing Water Sounds, Birds for Sleep* — Forest365 ([YouTube](https://www.youtube.com/watch?v=jtwb5k7OWGc)), excerpt at 10:00 |
| Singing Bowl | Warm, slowly beating singing bowl | Synthesised in Rust |
| Dream Pad | Evolving ambient chord pad | Synthesised in Rust |
| Brown Noise | Smoothed brown noise | Recording: *Smoothed Brown Noise* preview — Mind Amend ([mindamend.com](https://www.mindamend.com/shop/ambient-soundscapes/smoothed-brown-noise-8-hours/)), excerpt at 00:05 |

The four recordings belong to their respective creators (Calm, Peaceful Scenes, Forest365, Mind Amend) and are bundled here for personal, non-commercial listening; replace the files in `assets/sounds/` if you want different sources.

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
- Both sources end up as the same portable format: mono 44.1 kHz OGG Vorbis, stored as `custom_<slug>.ogg`. Imported sounds get stable ids of the form `custom:<slug>`; the six built-in ids never change.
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
- Network and authentication failures are shown as in-app notices. If Focus To-Do reports an expired session,
  sign out and sign in again.

![Groups page](screenshots/groups.png)

## Data

- State file: `%APPDATA%\Rust-To-Do\state.json` (pretty-printed JSON; delete the folder or use *Settings → Reset all data* to start fresh).
- *Reset all data* clears tasks, statistics and settings but keeps you signed in to Groups; use *Sign out* on the Groups page to remove the stored Focus To-Do session. Your imported sounds are kept too unless you tick **Also delete my imported sounds** in the confirmation.
- Timer runtime is intentionally not persisted — the app always starts on a fresh Focus timer with the saved durations.
- Sound settings (ringtone, calm sound, volume, auto-play) are stored with the other settings in `state.json`; older state files without them load with the defaults (Chime, Rain, 70 %, auto-play off). Ringtones and the two synthesised calm loops are generated in memory at first use; the four recorded calm loops are decoded from the embedded OGG files. Nothing is written to disk for the built-in sounds.
- Imported sounds live in `%APPDATA%\Rust-To-Do\sounds\`:
  - `custom_<slug>.ogg` — the audio clips (mono 44.1 kHz OGG Vorbis);
  - `library.json` — the library index: id, name, kind, file name, duration, crossfade, clip range, source (file or YouTube link) and creation date.
  - Selections in `state.json` refer to them by id (`custom:<slug>`). A missing or damaged library is harmless: unknown ids are repaired to the built-in defaults at startup.
- Import tools live in `%APPDATA%\Rust-To-Do\tools\` (`yt-dlp.exe`, `ffmpeg.exe`, `ffprobe.exe`, `deno.exe`, `tools.json`); temporary downloads and scratch files go to `%APPDATA%\Rust-To-Do\tmp\`, which is cleaned at startup.
