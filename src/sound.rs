//! Session-end ringtones, calm looping sounds and the audio playback engine
//! (rodio/cpal).
//!
//! - The real Focus To-Do ringtones (Timer, Bell1, Beeps, ...) and calm loops
//!   (Tic-tac, Countdown, Cafe, Rain, ...) are the official app's own audio
//!   files, transcoded to mono OGG Vorbis and embedded in the executable
//!   (`assets/sounds/focustodo/`, see `assets/sounds/README.md`).
//! - The six classic ringtones and the Singing Bowl / Dream Pad calm loops are
//!   synthesised in pure Rust the first time they are played.
//! - The Rain, Ocean Waves, Forest Brook and Brown Noise calm loops are short
//!   excerpts of real recordings embedded in the executable as OGG Vorbis
//!   (`assets/sounds/`, see `assets/sounds/README.md` for the sources).
//! - User-imported sounds (see `library.rs`) are OGG Vorbis clips loaded from
//!   `%APPDATA%\Rust-To-Do\sounds\` on demand, looped with a 3 s crossfade or
//!   faded out over 0.8 s for ringtones.
//! - Everything is cached in memory after its first use (built-in sounds
//!   forever, the last few imported clips in a small LRU cache).

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::io::Cursor;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use rodio::buffer::SamplesBuffer;
use rodio::decoder::Decoder;
use rodio::{OutputStream, OutputStreamHandle, Sink, Source};

use crate::library::{CustomSound, SoundKind, SoundLibrary};

pub const SAMPLE_RATE: u32 = 44_100;
const SR: f32 = SAMPLE_RATE as f32;

// ---------------------------------------------------------------------------
// Catalog
// ---------------------------------------------------------------------------

/// Session-end ringtones.
///
/// The classic six (`CLASSIC`) are synthesised in Rust and keep their original
/// ids (`chime`, `bell`, ...) so existing saved settings stay valid. The `Ft*`
/// variants (`FOCUS_TODO`) are the real ringtones shipped with the official
/// Focus To-Do app (ids `alm_*`), embedded from `assets/sounds/focustodo/`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alarm {
    // Synthesised classics.
    Chime,
    Bell,
    Digital,
    Marimba,
    Harp,
    Gong,
    // Official Focus To-Do ringtones.
    FtTimer,
    FtBell1,
    FtBell2,
    FtBeeps,
    FtBicycleBell,
    FtToyNoisemakerHonk,
    FtClownHorn,
    FtDrumCymbalCrash,
    FtWindChimes,
    FtAlarmBeep,
    FtCarHorn,
    FtMusic1,
    FtMusic2,
    FtPianoMusic,
    FtPartyHorn,
    FtRingTone,
    FtBirdcall,
    FtCockCrow,
    FtCuckoo,
    FtFanfare,
    FtMusic3,
    FtPercussion,
    FtSatellite,
    FtSchoolBell,
    FtVictory,
    FtWhistle,
    FtWindUp,
}

impl Default for Alarm {
    fn default() -> Self {
        Self::Chime
    }
}

impl Alarm {
    /// Synthesised ringtones (available since the first release).
    pub const CLASSIC: [Alarm; 6] = [
        Alarm::Chime,
        Alarm::Bell,
        Alarm::Digital,
        Alarm::Marimba,
        Alarm::Harp,
        Alarm::Gong,
    ];

    /// Real Focus To-Do ringtones, in the official app's order.
    pub const FOCUS_TODO: [Alarm; 27] = [
        Alarm::FtTimer,
        Alarm::FtBell1,
        Alarm::FtBell2,
        Alarm::FtBeeps,
        Alarm::FtBicycleBell,
        Alarm::FtToyNoisemakerHonk,
        Alarm::FtClownHorn,
        Alarm::FtDrumCymbalCrash,
        Alarm::FtWindChimes,
        Alarm::FtAlarmBeep,
        Alarm::FtCarHorn,
        Alarm::FtMusic1,
        Alarm::FtMusic2,
        Alarm::FtPianoMusic,
        Alarm::FtPartyHorn,
        Alarm::FtRingTone,
        Alarm::FtBirdcall,
        Alarm::FtCockCrow,
        Alarm::FtCuckoo,
        Alarm::FtFanfare,
        Alarm::FtMusic3,
        Alarm::FtPercussion,
        Alarm::FtSatellite,
        Alarm::FtSchoolBell,
        Alarm::FtVictory,
        Alarm::FtWhistle,
        Alarm::FtWindUp,
    ];

    /// Every built-in ringtone: classics first, then the official Focus To-Do set.
    pub const ALL: [Alarm; 33] = [
        Alarm::Chime,
        Alarm::Bell,
        Alarm::Digital,
        Alarm::Marimba,
        Alarm::Harp,
        Alarm::Gong,
        Alarm::FtTimer,
        Alarm::FtBell1,
        Alarm::FtBell2,
        Alarm::FtBeeps,
        Alarm::FtBicycleBell,
        Alarm::FtToyNoisemakerHonk,
        Alarm::FtClownHorn,
        Alarm::FtDrumCymbalCrash,
        Alarm::FtWindChimes,
        Alarm::FtAlarmBeep,
        Alarm::FtCarHorn,
        Alarm::FtMusic1,
        Alarm::FtMusic2,
        Alarm::FtPianoMusic,
        Alarm::FtPartyHorn,
        Alarm::FtRingTone,
        Alarm::FtBirdcall,
        Alarm::FtCockCrow,
        Alarm::FtCuckoo,
        Alarm::FtFanfare,
        Alarm::FtMusic3,
        Alarm::FtPercussion,
        Alarm::FtSatellite,
        Alarm::FtSchoolBell,
        Alarm::FtVictory,
        Alarm::FtWhistle,
        Alarm::FtWindUp,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Alarm::Chime => "chime",
            Alarm::Bell => "bell",
            Alarm::Digital => "digital",
            Alarm::Marimba => "marimba",
            Alarm::Harp => "harp",
            Alarm::Gong => "gong",
            Alarm::FtTimer => "alm_timer",
            Alarm::FtBell1 => "alm_bell1",
            Alarm::FtBell2 => "alm_bell2",
            Alarm::FtBeeps => "alm_beeps",
            Alarm::FtBicycleBell => "alm_bicyclebell",
            Alarm::FtToyNoisemakerHonk => "alm_toynoisemakerhonk",
            Alarm::FtClownHorn => "alm_clownhorn",
            Alarm::FtDrumCymbalCrash => "alm_drumcymbalcrash",
            Alarm::FtWindChimes => "alm_windchimes",
            Alarm::FtAlarmBeep => "alm_alarmbeep",
            Alarm::FtCarHorn => "alm_carhorn",
            Alarm::FtMusic1 => "alm_music1",
            Alarm::FtMusic2 => "alm_music2",
            Alarm::FtPianoMusic => "alm_pianomusic",
            Alarm::FtPartyHorn => "alm_partyhorn",
            Alarm::FtRingTone => "alm_ringtone",
            Alarm::FtBirdcall => "alm_birdcall",
            Alarm::FtCockCrow => "alm_cockcrow",
            Alarm::FtCuckoo => "alm_cuckoo",
            Alarm::FtFanfare => "alm_fanfare",
            Alarm::FtMusic3 => "alm_music3",
            Alarm::FtPercussion => "alm_percussion",
            Alarm::FtSatellite => "alm_satellite",
            Alarm::FtSchoolBell => "alm_schoolbell",
            Alarm::FtVictory => "alm_victory",
            Alarm::FtWhistle => "alm_whistle",
            Alarm::FtWindUp => "alm_windup",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Alarm::Chime => "Chime",
            Alarm::Bell => "Classic Bell",
            Alarm::Digital => "Digital Beep",
            Alarm::Marimba => "Marimba",
            Alarm::Harp => "Harp",
            Alarm::Gong => "Gong",
            _ => official_alarm_asset(self.id()).map_or("Focus To-Do ringtone", |a| a.name),
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Alarm::Chime => "Gentle three-note bell arpeggio",
            Alarm::Bell => "Bright classic alarm-clock bell",
            Alarm::Digital => "Crisp triple-beep watch alarm",
            Alarm::Marimba => "Warm wooden mallet notes",
            Alarm::Harp => "Sparkling plucked harp glissando",
            Alarm::Gong => "Deep, slowly blooming gong",
            _ => official_alarm_asset(self.id()).map_or("Official Focus To-Do sound", |a| a.desc),
        }
    }

    /// Mono 44.1 kHz samples (cached after first use).
    pub fn samples(self) -> Arc<Vec<f32>> {
        cached("alarm", self.id(), || synth_alarm(self))
    }
}

/// Calm sounds for concentration, played as seamless loops.
///
/// `CLASSIC` holds the original synthesised loops and recorded excerpts; the
/// `Ft*` variants (`FOCUS_TODO`) are the real background loops of the official
/// Focus To-Do app (ids `bgm_*`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Calm {
    // Synthesised loops and recorded excerpts.
    Rain,
    Ocean,
    Brook,
    Bowl,
    Pad,
    Brown,
    // Official Focus To-Do calm loops.
    FtTicking,
    FtFastTicking,
    FtWindWithCrickets,
    FtClassroom,
    FtWilderness,
    FtStream,
    FtOceanShore,
    FtRain,
    FtCofficeShop,
    FtFireBurning,
    FtLibrary,
    FtWindThroughTrees,
    FtFrogs,
    FtBrownNoise,
    FtMetronome,
}

impl Default for Calm {
    fn default() -> Self {
        Self::Rain
    }
}

impl Calm {
    /// Synthesised / recorded loops (available since the first release).
    pub const CLASSIC: [Calm; 6] = [
        Calm::Rain,
        Calm::Ocean,
        Calm::Brook,
        Calm::Bowl,
        Calm::Pad,
        Calm::Brown,
    ];

    /// Real Focus To-Do calm loops, in the official app's order.
    pub const FOCUS_TODO: [Calm; 15] = [
        Calm::FtTicking,
        Calm::FtFastTicking,
        Calm::FtWindWithCrickets,
        Calm::FtClassroom,
        Calm::FtWilderness,
        Calm::FtStream,
        Calm::FtOceanShore,
        Calm::FtRain,
        Calm::FtCofficeShop,
        Calm::FtFireBurning,
        Calm::FtLibrary,
        Calm::FtWindThroughTrees,
        Calm::FtFrogs,
        Calm::FtBrownNoise,
        Calm::FtMetronome,
    ];

    /// Every built-in calm sound: classics first, then the official Focus To-Do set.
    pub const ALL: [Calm; 21] = [
        Calm::Rain,
        Calm::Ocean,
        Calm::Brook,
        Calm::Bowl,
        Calm::Pad,
        Calm::Brown,
        Calm::FtTicking,
        Calm::FtFastTicking,
        Calm::FtWindWithCrickets,
        Calm::FtClassroom,
        Calm::FtWilderness,
        Calm::FtStream,
        Calm::FtOceanShore,
        Calm::FtRain,
        Calm::FtCofficeShop,
        Calm::FtFireBurning,
        Calm::FtLibrary,
        Calm::FtWindThroughTrees,
        Calm::FtFrogs,
        Calm::FtBrownNoise,
        Calm::FtMetronome,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Calm::Rain => "rain",
            Calm::Ocean => "ocean",
            Calm::Brook => "brook",
            Calm::Bowl => "bowl",
            Calm::Pad => "pad",
            Calm::Brown => "brown",
            Calm::FtTicking => "bgm_ticking",
            Calm::FtFastTicking => "bgm_fastticking",
            Calm::FtWindWithCrickets => "bgm_windwithcrickets",
            Calm::FtClassroom => "bgm_classroom",
            Calm::FtWilderness => "bgm_wilderness",
            Calm::FtStream => "bgm_stream",
            Calm::FtOceanShore => "bgm_oceanshore",
            Calm::FtRain => "bgm_rain",
            Calm::FtCofficeShop => "bgm_cofficeshop",
            Calm::FtFireBurning => "bgm_fireburning",
            Calm::FtLibrary => "bgm_library",
            Calm::FtWindThroughTrees => "bgm_windthroughtrees",
            Calm::FtFrogs => "bgm_frogs",
            Calm::FtBrownNoise => "bgm_brownnoise",
            Calm::FtMetronome => "bgm_metronome",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Calm::Rain => "Rain",
            Calm::Ocean => "Ocean Waves",
            Calm::Brook => "Forest Brook",
            Calm::Bowl => "Singing Bowl",
            Calm::Pad => "Dream Pad",
            Calm::Brown => "Brown Noise",
            _ => official_calm_asset(self.id()).map_or("Focus To-Do calm loop", |a| a.name),
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Calm::Rain => "Soft rainfall to mask distractions",
            Calm::Ocean => "Slow waves on a quiet shore",
            Calm::Brook => "Babbling stream and distant birds",
            Calm::Bowl => "Warm, slowly beating singing bowl",
            Calm::Pad => "Evolving ambient chord pad",
            Calm::Brown => "Deep warm noise that smooths edges",
            _ => official_calm_asset(self.id()).map_or("Official Focus To-Do sound", |a| a.desc),
        }
    }

    /// Seamlessly looping mono 44.1 kHz samples (cached after first use).
    pub fn samples(self) -> Arc<Vec<f32>> {
        cached("calm", self.id(), || synth_calm(self))
    }
}

fn cached(kind: &str, id: &str, make: impl FnOnce() -> Vec<f32>) -> Arc<Vec<f32>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Vec<f32>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = format!("{kind}:{id}");
    if let Ok(map) = cache.lock() {
        if let Some(found) = map.get(&key) {
            return found.clone();
        }
    }
    let made = Arc::new(make());
    if let Ok(mut map) = cache.lock() {
        map.insert(key, made.clone());
    }
    made
}

/// One official Focus To-Do sound: its stable id, the name shown in the
/// official app, a short description and the embedded OGG Vorbis audio.
struct OfficialSound {
    id: &'static str,
    name: &'static str,
    desc: &'static str,
    bytes: &'static [u8],
}

/// Real ringtones from Focus To-Do's official Chrome extension (v7.2.0,
/// `WebContent/audio/alm_*.mp3`), transcoded to mono 44.1 kHz OGG Vorbis.
/// Names are the official English strings; durations are the clip lengths.
const OFFICIAL_ALARMS: [OfficialSound; 27] = [
    OfficialSound { id: "alm_timer", name: "Timer", desc: "Focus To-Do ringtone - 4.7 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_timer.ogg") },
    OfficialSound { id: "alm_bell1", name: "Bell1", desc: "Focus To-Do ringtone - 1.2 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_bell1.ogg") },
    OfficialSound { id: "alm_bell2", name: "Bell2", desc: "Focus To-Do ringtone - 1.4 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_bell2.ogg") },
    OfficialSound { id: "alm_beeps", name: "Beeps", desc: "Focus To-Do ringtone - 1.3 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_beeps.ogg") },
    OfficialSound { id: "alm_bicyclebell", name: "Bicycle Bell", desc: "Focus To-Do ringtone - 5.6 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_bicyclebell.ogg") },
    OfficialSound { id: "alm_toynoisemakerhonk", name: "Toy Noisemaker Honk", desc: "Focus To-Do ringtone - 1.2 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_toynoisemakerhonk.ogg") },
    OfficialSound { id: "alm_clownhorn", name: "Clown Horn", desc: "Focus To-Do ringtone - 2.4 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_clownhorn.ogg") },
    OfficialSound { id: "alm_drumcymbalcrash", name: "Drum Cymbal Crash", desc: "Focus To-Do ringtone - 4.5 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_drumcymbalcrash.ogg") },
    OfficialSound { id: "alm_windchimes", name: "Wind Chimes", desc: "Focus To-Do ringtone - 3.5 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_windchimes.ogg") },
    OfficialSound { id: "alm_alarmbeep", name: "Alarm Beep", desc: "Focus To-Do ringtone - 1.5 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_alarmbeep.ogg") },
    OfficialSound { id: "alm_carhorn", name: "Klaxon", desc: "Focus To-Do ringtone - 0.6 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_carhorn.ogg") },
    OfficialSound { id: "alm_music1", name: "Musical1", desc: "Focus To-Do ringtone - 1.4 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_music1.ogg") },
    OfficialSound { id: "alm_music2", name: "Musical2", desc: "Focus To-Do ringtone - 2.7 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_music2.ogg") },
    OfficialSound { id: "alm_pianomusic", name: "Piano Music", desc: "Focus To-Do ringtone - 3.2 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_pianomusic.ogg") },
    OfficialSound { id: "alm_partyhorn", name: "Party Horn", desc: "Focus To-Do ringtone - 2.4 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_partyhorn.ogg") },
    OfficialSound { id: "alm_ringtone", name: "Ring Tone", desc: "Focus To-Do ringtone - 2.1 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_ringtone.ogg") },
    OfficialSound { id: "alm_birdcall", name: "Birdcall", desc: "Focus To-Do ringtone - 1.7 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_birdcall.ogg") },
    OfficialSound { id: "alm_cockcrow", name: "Cock", desc: "Focus To-Do ringtone - 3.0 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_cockcrow.ogg") },
    OfficialSound { id: "alm_cuckoo", name: "Cuckoo", desc: "Focus To-Do ringtone - 3.5 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_cuckoo.ogg") },
    OfficialSound { id: "alm_fanfare", name: "Victory Trumpets", desc: "Focus To-Do ringtone - 8.1 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_fanfare.ogg") },
    OfficialSound { id: "alm_music3", name: "Musical3", desc: "Focus To-Do ringtone - 0.7 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_music3.ogg") },
    OfficialSound { id: "alm_percussion", name: "Percussion Instrument", desc: "Focus To-Do ringtone - 3.5 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_percussion.ogg") },
    OfficialSound { id: "alm_satellite", name: "Satellite", desc: "Focus To-Do ringtone - 3.0 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_satellite.ogg") },
    OfficialSound { id: "alm_schoolbell", name: "School Bell", desc: "Focus To-Do ringtone - 3.7 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_schoolbell.ogg") },
    OfficialSound { id: "alm_victory", name: "Triumph", desc: "Focus To-Do ringtone - 3.4 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_victory.ogg") },
    OfficialSound { id: "alm_whistle", name: "Whistle", desc: "Focus To-Do ringtone - 0.5 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_whistle.ogg") },
    OfficialSound { id: "alm_windup", name: "Winding Up a Clock", desc: "Focus To-Do ringtone - 1.1 s", bytes: include_bytes!("../assets/sounds/focustodo/alm_windup.ogg") },
];

/// Real calm loops from Focus To-Do's official Chrome extension (v7.2.0,
/// `WebContent/audio/bgm_*.m4a`), transcoded to mono 44.1 kHz OGG Vorbis.
/// `bgm_Mute` ("None") is not a sound and has no asset.
const OFFICIAL_CALMS: [OfficialSound; 15] = [
    OfficialSound { id: "bgm_ticking", name: "Tic-tac", desc: "Focus To-Do loop - 0:09", bytes: include_bytes!("../assets/sounds/focustodo/bgm_ticking.ogg") },
    OfficialSound { id: "bgm_fastticking", name: "Countdown", desc: "Focus To-Do loop - 0:26", bytes: include_bytes!("../assets/sounds/focustodo/bgm_fastticking.ogg") },
    OfficialSound { id: "bgm_windwithcrickets", name: "Wind With Crickets", desc: "Focus To-Do loop - 2:00", bytes: include_bytes!("../assets/sounds/focustodo/bgm_windwithcrickets.ogg") },
    OfficialSound { id: "bgm_classroom", name: "Class Room", desc: "Focus To-Do loop - 3:54", bytes: include_bytes!("../assets/sounds/focustodo/bgm_classroom.ogg") },
    OfficialSound { id: "bgm_wilderness", name: "Wilderness", desc: "Focus To-Do loop - 1:25", bytes: include_bytes!("../assets/sounds/focustodo/bgm_wilderness.ogg") },
    OfficialSound { id: "bgm_stream", name: "Stream", desc: "Focus To-Do loop - 1:24", bytes: include_bytes!("../assets/sounds/focustodo/bgm_stream.ogg") },
    OfficialSound { id: "bgm_oceanshore", name: "Ocean Shore", desc: "Focus To-Do loop - 1:28", bytes: include_bytes!("../assets/sounds/focustodo/bgm_oceanshore.ogg") },
    OfficialSound { id: "bgm_rain", name: "Rain", desc: "Focus To-Do loop - 3:02", bytes: include_bytes!("../assets/sounds/focustodo/bgm_rain.ogg") },
    OfficialSound { id: "bgm_cofficeshop", name: "Cafe", desc: "Focus To-Do loop - 5:22", bytes: include_bytes!("../assets/sounds/focustodo/bgm_cofficeshop.ogg") },
    OfficialSound { id: "bgm_fireburning", name: "Bonfire", desc: "Focus To-Do loop - 1:34", bytes: include_bytes!("../assets/sounds/focustodo/bgm_fireburning.ogg") },
    OfficialSound { id: "bgm_library", name: "Library", desc: "Focus To-Do loop - 2:06", bytes: include_bytes!("../assets/sounds/focustodo/bgm_library.ogg") },
    OfficialSound { id: "bgm_windthroughtrees", name: "Wind", desc: "Focus To-Do loop - 0:24", bytes: include_bytes!("../assets/sounds/focustodo/bgm_windthroughtrees.ogg") },
    OfficialSound { id: "bgm_frogs", name: "Frogs At Night", desc: "Focus To-Do loop - 2:15", bytes: include_bytes!("../assets/sounds/focustodo/bgm_frogs.ogg") },
    OfficialSound { id: "bgm_brownnoise", name: "Brown Noise", desc: "Focus To-Do loop - 1:13", bytes: include_bytes!("../assets/sounds/focustodo/bgm_brownnoise.ogg") },
    OfficialSound { id: "bgm_metronome", name: "Metronome", desc: "Focus To-Do loop - 0:23", bytes: include_bytes!("../assets/sounds/focustodo/bgm_metronome.ogg") },
];

fn official_alarm_asset(id: &str) -> Option<&'static OfficialSound> {
    OFFICIAL_ALARMS.iter().find(|s| s.id == id)
}

fn official_calm_asset(id: &str) -> Option<&'static OfficialSound> {
    OFFICIAL_CALMS.iter().find(|s| s.id == id)
}

/// Prepares an official Focus To-Do ringtone: decoded to mono 44.1 kHz,
/// peak-matched to the classic ringtones, with short silent edges so playback
/// never clicks. The full clip plays once, exactly as in Focus To-Do.
fn official_alarm(asset: Option<&'static OfficialSound>) -> Vec<f32> {
    let Some(asset) = asset else {
        return vec![0.0; SAMPLE_RATE as usize];
    };
    let mut samples = decode_ogg(asset.bytes);
    if samples.is_empty() {
        eprintln!("Rust-To-Do: could not decode embedded ringtone {}", asset.id);
        return vec![0.0; SAMPLE_RATE as usize];
    }
    fade_edges(&mut samples, 0.003, 0.020);
    normalize_peak(&mut samples, 0.82);
    samples
}

/// Prepares an official Focus To-Do calm loop. The official app loops these
/// files as-is; most loop cleanly, and for the few ambience tracks whose loop
/// point jumps more than a normal sample step a short equal-power crossfade
/// (0.25 s) smooths the seam. Levels are matched to the other calm sounds.
fn official_calm(asset: Option<&'static OfficialSound>) -> Vec<f32> {
    let Some(asset) = asset else {
        return vec![0.0; 5 * SAMPLE_RATE as usize];
    };
    let mut samples = decode_ogg(asset.bytes);
    if samples.is_empty() {
        eprintln!("Rust-To-Do: could not decode embedded calm sound {}", asset.id);
        return vec![0.0; 5 * SAMPLE_RATE as usize];
    }
    let xf = (0.25 * SR) as usize;
    if samples.len() > xf * 3 {
        let len = samples.len();
        let mid = len / 2;
        let n = 44_100.min(len - mid - 1);
        if n > 0 {
            let mean_step = (mid..mid + n)
                .map(|i| (samples[i + 1] - samples[i]).abs())
                .sum::<f32>()
                / n as f32;
            let seam = (samples[0] - samples[len - 1]).abs();
            if seam > mean_step * 2.5 + 0.002 {
                samples = crossfade_loop(samples, len - xf, xf);
            }
        }
    }
    normalize_rms_soft(&mut samples, 0.09, 0.80);
    samples
}

fn synth_alarm(alarm: Alarm) -> Vec<f32> {
    match alarm {
        Alarm::Chime => chime(),
        Alarm::Bell => bell(),
        Alarm::Digital => digital(),
        Alarm::Marimba => marimba(),
        Alarm::Harp => harp(),
        Alarm::Gong => gong(),
        _ => official_alarm(official_alarm_asset(alarm.id())),
    }
}

/// The four calm sounds taken from real recordings (see `assets/sounds/README.md`).
/// Each file is a 45 s mono 44.1 kHz OGG Vorbis excerpt; at load time the last
/// few seconds are blended into the opening to make the loop seamless.
const RAIN_OGG: &[u8] = include_bytes!("../assets/sounds/rain.ogg");
const OCEAN_OGG: &[u8] = include_bytes!("../assets/sounds/ocean.ogg");
const BROOK_OGG: &[u8] = include_bytes!("../assets/sounds/brook.ogg");
const BROWN_OGG: &[u8] = include_bytes!("../assets/sounds/brown.ogg");

fn synth_calm(calm: Calm) -> Vec<f32> {
    match calm {
        Calm::Rain => recording(RAIN_OGG, 4.0),
        Calm::Ocean => recording(OCEAN_OGG, 4.0),
        Calm::Brook => recording(BROOK_OGG, 4.0),
        Calm::Brown => recording(BROWN_OGG, 4.0),
        Calm::Bowl => bowl(),
        Calm::Pad => pad(),
        _ => official_calm(official_calm_asset(calm.id())),
    }
}

// ---------------------------------------------------------------------------
// DSP helpers
// ---------------------------------------------------------------------------

/// Small deterministic xorshift PRNG so every sound is identical each run.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 32) as u32
    }

    fn uni(&mut self) -> f32 {
        self.next_u32() as f32 / 4_294_967_296.0
    }

    /// Uniform in [-1, 1).
    fn bipolar(&mut self) -> f32 {
        self.uni() * 2.0 - 1.0
    }
}

fn silence(secs: f32) -> Vec<f32> {
    vec![0.0; (secs * SR).round() as usize]
}

/// Adds one exponentially decaying sine partial starting at `start`.
fn add_partial(buf: &mut [f32], start: usize, freq: f32, amp: f32, tau: f32, attack: f32, phase: f32) {
    let n = ((tau * 7.0).min(8.0) * SR) as usize;
    let n = n.min(buf.len().saturating_sub(start));
    let inv_tau = 1.0 / tau.max(1e-4);
    let w = TAU * freq;
    for i in 0..n {
        let t = i as f32 / SR;
        let a = if attack > 0.0 { (t / attack).min(1.0) } else { 1.0 };
        let env = a * (-t * inv_tau).exp();
        buf[start + i] += amp * env * (w * t + phase).sin();
    }
}

/// Adds a bell-like note built from inharmonic partials `(ratio, amp, tau_scale)`.
fn add_bell(
    buf: &mut [f32],
    start: usize,
    freq: f32,
    amp: f32,
    tau: f32,
    partials: &[(f32, f32, f32)],
    attack: f32,
) {
    for &(ratio, pamp, ptau) in partials {
        add_partial(buf, start, freq * ratio, amp * pamp, tau * ptau, attack, 0.0);
    }
}

/// Fades the very start and end of a finite sound so it never clicks.
fn fade_edges(buf: &mut [f32], fade_in: f32, fade_out: f32) {
    let n_in = ((fade_in * SR) as usize).min(buf.len());
    for i in 0..n_in {
        buf[i] *= i as f32 / n_in as f32;
    }
    let n_out = ((fade_out * SR) as usize).min(buf.len());
    let len = buf.len();
    for i in 0..n_out {
        buf[len - 1 - i] *= i as f32 / n_out as f32;
    }
}

/// Fades the last `secs` seconds of a buffer to silence (used for imported
/// ringtones, which end on a 0.8 s fade-out).
fn fade_tail(buf: &mut [f32], secs: f32) {
    let n = ((secs * SR) as usize).min(buf.len());
    let len = buf.len();
    for i in 0..n {
        buf[len - 1 - i] *= i as f32 / n as f32;
    }
}

fn normalize_peak(buf: &mut [f32], target: f32) {
    let peak = buf.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    if peak > 1e-6 {
        let g = target / peak;
        for v in buf.iter_mut() {
            *v *= g;
        }
    }
}

fn normalize_rms(buf: &mut [f32], target_rms: f32, max_peak: f32) {
    let rms = (buf.iter().map(|v| v * v).sum::<f32>() / buf.len().max(1) as f32).sqrt();
    if rms < 1e-9 {
        return;
    }
    let peak = buf.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    let g = (target_rms / rms).min(max_peak / peak.max(1e-9));
    for v in buf.iter_mut() {
        *v *= g;
    }
}

/// Scales a recording to `target_rms` and rounds off rare peaks above a soft
/// knee that asymptotically approaches `ceiling`. Field recordings have a much
/// higher crest factor than synthesised loops, so plain peak capping would
/// leave them far too quiet next to the other calm sounds.
fn normalize_rms_soft(buf: &mut [f32], target_rms: f32, ceiling: f32) {
    let rms = (buf.iter().map(|v| v * v).sum::<f32>() / buf.len().max(1) as f32).sqrt();
    if rms < 1e-9 {
        return;
    }
    let gain = target_rms / rms;
    let knee = ceiling * 0.75;
    let span = (ceiling - knee).max(1e-6);
    for v in buf.iter_mut() {
        let x = *v * gain;
        let a = x.abs();
        *v = if a <= knee {
            x
        } else {
            x.signum() * (knee + span * ((a - knee) / span).tanh())
        };
    }
}

/// Turns `buf` (length `len + xf`) into a seamless loop of length `len` by
/// equal-power blending the tail continuation into the head.
fn crossfade_loop(mut buf: Vec<f32>, len: usize, xf: usize) -> Vec<f32> {
    assert!(buf.len() >= len + xf);
    for i in 0..xf {
        let t = i as f32 / xf as f32;
        let w_head = (t * FRAC_PI_2).sin();
        let w_tail = (t * FRAC_PI_2).cos();
        buf[i] = buf[i] * w_head + buf[len + i] * w_tail;
    }
    buf.truncate(len);
    buf
}

// ---------------------------------------------------------------------------
// Ringtones (finite, 1.4 - 4.6 s)
// ---------------------------------------------------------------------------

fn chime() -> Vec<f32> {
    let mut buf = silence(3.0);
    // Soft bell: strong fundamental with faint inharmonic bell partials.
    const BELL: [(f32, f32, f32); 3] = [(1.0, 1.0, 1.0), (2.76, 0.30, 0.42), (5.40, 0.12, 0.22)];
    let notes: [(f32, f32, f32, f32); 4] = [
        (783.99, 0.00, 0.62, 0.80),  // G5
        (1046.50, 0.16, 0.62, 0.80), // C6
        (1318.51, 0.32, 0.78, 0.80), // E6
        (1567.98, 0.48, 0.95, 0.55), // G6
    ];
    for (f, t, tau, amp) in notes {
        add_bell(&mut buf, (t * SR) as usize, f, amp, tau, &BELL, 0.004);
    }
    fade_edges(&mut buf, 0.002, 0.35);
    normalize_peak(&mut buf, 0.82);
    buf
}

fn bell() -> Vec<f32> {
    let mut buf = silence(2.1);
    // Metallic alarm-clock bell partials.
    const BELL: [(f32, f32, f32); 6] = [
        (1.0, 1.0, 1.0),
        (2.0, 0.50, 0.75),
        (2.76, 0.38, 0.55),
        (3.60, 0.22, 0.45),
        (5.40, 0.14, 0.30),
        (7.20, 0.07, 0.22),
    ];
    let base = 932.33; // Bb5
    for k in 0..4 {
        let start = ((k as f32 * 0.38) * SR) as usize;
        add_bell(&mut buf, start, base, 0.85, 0.32, &BELL, 0.002);
        // tiny clapper tick
        add_partial(&mut buf, start, 2900.0, 0.12, 0.012, 0.0005, 0.0);
    }
    fade_edges(&mut buf, 0.002, 0.2);
    normalize_peak(&mut buf, 0.85);
    buf
}

fn digital() -> Vec<f32> {
    let mut buf = silence(1.42);
    let f = 1046.5; // C6
    let dur = 0.085_f32;
    for group in [0.0_f32, 0.9] {
        for k in 0..3 {
            let start = ((group + k as f32 * 0.13) * SR) as usize;
            let n = (dur * SR) as usize;
            for i in 0..n {
                if start + i >= buf.len() {
                    break;
                }
                let t = i as f32 / SR;
                let edge = (t / 0.004).min(1.0) * ((dur - t) / 0.008).min(1.0);
                let ph = TAU * f * t;
                let s = ph.sin() + 0.30 * (3.0 * ph).sin() + 0.16 * (5.0 * ph).sin();
                buf[start + i] += 0.5 * edge.max(0.0) * s;
            }
        }
    }
    fade_edges(&mut buf, 0.001, 0.05);
    // Beeps are nearly continuous tones, so match their loudness (RMS) rather
    // than their peak to keep all ringtones at a similar level.
    normalize_rms(&mut buf, 0.19, 0.85);
    buf
}

fn marimba() -> Vec<f32> {
    let mut buf = silence(2.7);
    let add_note = |buf: &mut [f32], t0: f32, f: f32, amp: f32, tau: f32| {
        let start = (t0 * SR) as usize;
        // Marimba bar: fundamental, strong 4th partial, brief 9th partial, soft octave.
        add_partial(buf, start, f, amp, tau, 0.003, 0.0);
        add_partial(buf, start, f * 4.0, amp * 0.32, tau * 0.22, 0.001, 0.3);
        add_partial(buf, start, f * 9.2, amp * 0.08, tau * 0.07, 0.001, 1.1);
        add_partial(buf, start, f * 2.0, amp * 0.10, tau * 0.60, 0.003, 0.0);
    };
    let notes: [(f32, f32, f32, f32); 5] = [
        (0.00, 523.25, 0.55, 0.55),  // C5
        (0.17, 659.25, 0.52, 0.50),  // E5
        (0.34, 783.99, 0.52, 0.50),  // G5
        (0.51, 1046.50, 0.58, 0.60), // C6
        (0.70, 1318.51, 0.46, 0.75), // E6
    ];
    for (t0, f, amp, tau) in notes {
        add_note(&mut buf, t0, f, amp, tau);
    }
    fade_edges(&mut buf, 0.001, 0.35);
    normalize_peak(&mut buf, 0.8);
    buf
}

/// Karplus-Strong plucked string appended at `t0`.
fn pluck(buf: &mut [f32], t0: f32, freq: f32, dur: f32, amp: f32, tau: f32, seed: u64) {
    let n = (SR / freq).round().max(2.0) as usize;
    let mut rng = Rng::new(seed);
    let mut ring = Vec::with_capacity(n);
    let mut lp = 0.0_f32;
    for _ in 0..n {
        let x = rng.bipolar();
        lp += 0.55 * (x - lp);
        ring.push(lp);
    }
    let mean = ring.iter().sum::<f32>() / n as f32;
    for v in &mut ring {
        *v -= mean;
    }
    let g = (-(n as f32) / (SR * tau)).exp().min(0.9995);
    let a = 0.15_f32; // gentle loop low-pass (string damping)
    let start = (t0 * SR) as usize;
    let total = ((dur * SR) as usize).min(buf.len().saturating_sub(start));
    let mut idx = 0usize;
    for i in 0..total {
        let cur = ring[idx];
        let next = ring[(idx + 1) % n];
        ring[idx] = g * ((1.0 - a) * cur + a * next);
        idx += 1;
        if idx == n {
            idx = 0;
        }
        let w = (i as f32 / (0.001 * SR)).min(1.0);
        buf[start + i] += amp * w * cur;
    }
}

fn harp() -> Vec<f32> {
    let mut buf = silence(3.0);
    let gliss: [f32; 8] = [
        523.25,  // C5
        587.33,  // D5
        659.25,  // E5
        783.99,  // G5
        880.00,  // A5
        1046.50, // C6
        1318.51, // E6
        1567.98, // G6
    ];
    for (i, f) in gliss.iter().enumerate() {
        pluck(&mut buf, i as f32 * 0.075, *f, 2.3, 0.60, 0.9, i as u64 + 11);
    }
    // Final C major chord rings out.
    for (k, f) in [523.25_f32, 1046.50, 1318.51, 1567.98].iter().enumerate() {
        pluck(&mut buf, 0.70 + k as f32 * 0.012, *f, 2.1, 0.46, 1.2, 50 + k as u64);
    }
    fade_edges(&mut buf, 0.002, 0.4);
    // Plucked strings have very tall first transients; round them off so the
    // ringing body is as audible as the other ringtones at the same peak.
    let peak = buf.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    let knee = (peak * 0.42).max(1e-6);
    for v in buf.iter_mut() {
        *v = (*v / knee).tanh() * knee;
    }
    normalize_peak(&mut buf, 0.82);
    buf
}

fn gong() -> Vec<f32> {
    let mut buf = silence(4.6);
    let base = 98.0_f32; // G2
    // (ratio, amp, tau, beat Hz)
    let partials: [(f32, f32, f32, f32); 10] = [
        (0.5, 0.35, 3.6, 0.0),
        (1.0, 1.00, 3.4, 0.35),
        (1.48, 0.62, 2.8, 0.55),
        (2.02, 0.50, 2.3, 0.80),
        (2.56, 0.40, 1.9, 1.10),
        (3.10, 0.30, 1.5, 1.40),
        (3.78, 0.22, 1.2, 1.80),
        (4.52, 0.16, 0.95, 2.10),
        (5.31, 0.11, 0.75, 2.60),
        (6.24, 0.07, 0.55, 3.00),
    ];
    for (k, &(ratio, amp, tau, beat)) in partials.iter().enumerate() {
        let f = base * ratio;
        // Higher partials bloom a little later, like a struck gong.
        let attack = 0.02 + 0.012 * k as f32;
        add_partial(&mut buf, 0, f, amp * 0.6, tau, attack, 0.0);
        if beat > 0.0 {
            // Slightly detuned twin gives the slow gong shimmer.
            add_partial(&mut buf, 0, f + beat, amp * 0.35, tau * 0.9, attack, 0.7);
        }
    }
    fade_edges(&mut buf, 0.003, 0.6);
    normalize_peak(&mut buf, 0.84);
    buf
}

// ---------------------------------------------------------------------------
// Calm loops
// ---------------------------------------------------------------------------

/// Decodes an OGG Vorbis file (built-in recording or imported clip) into mono
/// 44.1 kHz samples.
fn decode_ogg(bytes: &[u8]) -> Vec<f32> {
    // rodio's `Decoder::new` requires a `'static` reader, so decode from an
    // owned copy of the bytes.
    let Ok(decoder) = Decoder::new(Cursor::new(bytes.to_vec())) else {
        return Vec::new();
    };
    let src_rate = decoder.sample_rate();
    let channels = decoder.channels().max(1) as usize;
    let interleaved: Vec<f32> = decoder.convert_samples::<f32>().collect();
    let mono: Vec<f32> = if channels == 1 {
        interleaved
    } else {
        interleaved
            .chunks(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect()
    };
    if src_rate == SAMPLE_RATE || mono.is_empty() {
        return mono;
    }
    // The bundled files are already mono 44.1 kHz; this linear resample only
    // protects against a future replacement asset encoded at another rate.
    let ratio = src_rate as f64 / SAMPLE_RATE as f64;
    let out_len = (mono.len() as f64 / ratio).floor() as usize;
    (0..out_len)
        .map(|i| {
            let pos = i as f64 * ratio;
            let idx = pos as usize;
            let frac = (pos - idx as f64) as f32;
            let a = mono[idx.min(mono.len() - 1)];
            let b = mono[(idx + 1).min(mono.len() - 1)];
            a + (b - a) * frac
        })
        .collect()
}

/// Turns an embedded recording into a seamless, level-matched calm loop.
fn recording(bytes: &'static [u8], crossfade_secs: f32) -> Vec<f32> {
    let mut samples = decode_ogg(bytes);
    let xf = (crossfade_secs * SR) as usize;
    if samples.len() > xf * 3 {
        let len = samples.len() - xf;
        samples = crossfade_loop(samples, len, xf);
    }
    if samples.is_empty() {
        // Never expected (the assets are embedded and covered by tests); keep
        // playback safe by falling back to a few seconds of silence.
        return vec![0.0; 5 * SAMPLE_RATE as usize];
    }
    normalize_rms_soft(&mut samples, 0.09, 0.80);
    samples
}

fn bowl() -> Vec<f32> {
    let loop_secs = 12.0_f32;
    let len = (loop_secs * SR) as usize;
    let mut buf = vec![0.0_f32; len];
    // Snap frequencies to the loop's harmonic grid so the result is exactly
    // periodic (no crossfade needed).
    let snap = |f: f32| -> f32 { (f * loop_secs).round() / loop_secs };
    // (freq, amp, beat Hz, lfo cycles per loop; 0 = steady)
    let voices: [(f32, f32, f32, f32); 8] = [
        (216.0, 1.00, 0.7, 1.0),
        (432.0, 0.42, 0.9, 2.0),
        (648.0, 0.18, 1.1, 3.0),
        (759.0, 0.20, 0.5, 2.0),
        (864.0, 0.10, 1.3, 0.0),
        (1080.0, 0.07, 1.7, 0.0),
        (1320.0, 0.045, 2.1, 3.0),
        (1728.0, 0.025, 2.6, 0.0),
    ];
    for (k, &(f, amp, beat, lfo)) in voices.iter().enumerate() {
        let f1 = snap(f);
        let f2 = snap(f + beat);
        let lfo_ph = k as f32 * 1.7;
        for i in 0..len {
            let t = i as f32 / SR;
            let l = if lfo > 0.0 {
                0.78 + 0.22 * (TAU * lfo * t / loop_secs + lfo_ph).sin()
            } else {
                1.0
            };
            let p1 = (TAU * f1 * t).sin();
            let p2 = (TAU * f2 * t + 0.6).sin();
            buf[i] += amp * l * (p1 * 0.62 + p2 * 0.38);
        }
    }
    // One slow breath per loop.
    for i in 0..len {
        let t = i as f32 / SR;
        buf[i] *= 0.88 + 0.12 * (TAU * t / loop_secs).sin();
    }
    normalize_rms(&mut buf, 0.10, 0.55);
    buf
}

fn pad() -> Vec<f32> {
    let loop_secs = 16.0_f32;
    let len = (loop_secs * SR) as usize;
    let mut buf = vec![0.0_f32; len];
    // 1/16 Hz grid: every component completes whole cycles in the loop.
    let snap = |f: f32| -> f32 { (f * loop_secs).round() / loop_secs };
    let chord: [(f32, f32); 7] = [
        (130.81, 0.90), // C3
        (196.00, 0.70), // G3
        (261.63, 0.55), // C4
        (329.63, 0.55), // E4
        (392.00, 0.42), // G4
        (493.88, 0.34), // B4
        (587.33, 0.20), // D5
    ];
    for (k, &(f, amp)) in chord.iter().enumerate() {
        let f1 = snap(f);
        let f2 = snap(f + 0.31 + 0.11 * k as f32); // slow shimmer beat
        let cycles = 1.0 + (k % 3) as f32;
        let phi = k as f32 * 2.1;
        for i in 0..len {
            let t = i as f32 / SR;
            let l = 0.60 + 0.40 * (0.5 + 0.5 * (TAU * cycles * t / loop_secs + phi).sin());
            let p1 = (TAU * f1 * t).sin();
            let p2 = (TAU * f2 * t + phi).sin();
            let warm = p1 + 0.22 * (TAU * 2.0 * f1 * t + 0.4).sin() + 0.06 * (TAU * 3.0 * f1 * t).sin();
            buf[i] += amp * l * (warm * 0.55 + p2 * 0.45);
        }
    }
    normalize_rms(&mut buf, 0.10, 0.55);
    buf
}

// ---------------------------------------------------------------------------
// Imported sounds
// ---------------------------------------------------------------------------

/// How many imported clips stay decoded in memory (least recently used out).
const CUSTOM_CACHE_MAX: usize = 4;

fn custom_cache() -> &'static Mutex<Vec<(String, Arc<Vec<f32>>)>> {
    static CACHE: OnceLock<Mutex<Vec<(String, Arc<Vec<f32>>)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Vec::new()))
}

/// Decodes and prepares a user-imported clip, keeping the last few in an LRU
/// cache. Ringtones are peak-matched and end on a 0.8 s fade-out; calm sounds
/// are blended into a seamless loop with their crossfade and level-matched to
/// the built-in recordings.
fn custom_samples(lib: &SoundLibrary, sound: &CustomSound) -> Option<Arc<Vec<f32>>> {
    let key = sound.cache_key(sound.kind);
    if let Ok(mut cache) = custom_cache().lock() {
        if let Some(idx) = cache.iter().position(|(k, _)| *k == key) {
            let hit = cache.remove(idx);
            let data = hit.1.clone();
            cache.push(hit);
            return Some(data);
        }
    }
    let path = lib.path_of(sound);
    let bytes = std::fs::read(&path).ok()?;
    let mut samples = decode_ogg(&bytes);
    if samples.is_empty() {
        eprintln!("Rust-To-Do: could not decode {}", path.display());
        return None;
    }
    match sound.kind {
        SoundKind::Alarm => {
            normalize_peak(&mut samples, 0.82);
            fade_tail(&mut samples, 0.8);
        }
        SoundKind::Calm => {
            let xf = ((sound.crossfade_ms as f32 / 1000.0) * SR).round() as usize;
            if xf > 0 && samples.len() > xf * 3 {
                let len = samples.len() - xf;
                samples = crossfade_loop(samples, len, xf);
            }
            normalize_rms_soft(&mut samples, 0.09, 0.80);
        }
    }
    let data = Arc::new(samples);
    if let Ok(mut cache) = custom_cache().lock() {
        cache.push((key, data.clone()));
        while cache.len() > CUSTOM_CACHE_MAX {
            cache.remove(0);
        }
    }
    Some(data)
}

fn alarm_samples(id: &str, lib: &SoundLibrary) -> Option<Arc<Vec<f32>>> {
    if let Some(alarm) = Alarm::from_id(id) {
        return Some(alarm.samples());
    }
    let custom = lib.get(id)?;
    if custom.kind != SoundKind::Alarm {
        return None;
    }
    custom_samples(lib, custom)
}

fn calm_samples(id: &str, lib: &SoundLibrary) -> Option<Arc<Vec<f32>>> {
    if let Some(calm) = Calm::from_id(id) {
        return Some(calm.samples());
    }
    let custom = lib.get(id)?;
    if custom.kind != SoundKind::Calm {
        return None;
    }
    custom_samples(lib, custom)
}

// ---------------------------------------------------------------------------
// Playback engine
// ---------------------------------------------------------------------------

/// Endless source that replays the same sample buffer forever.
struct LoopSource {
    data: Arc<Vec<f32>>,
    pos: usize,
}

impl Iterator for LoopSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.data.is_empty() {
            return None;
        }
        let s = self.data[self.pos];
        self.pos += 1;
        if self.pos >= self.data.len() {
            self.pos = 0;
        }
        Some(s)
    }
}

impl Source for LoopSource {
    fn current_frame_len(&self) -> Option<usize> {
        Some(self.data.len())
    }

    fn channels(&self) -> u16 {
        1
    }

    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// Owns the audio output stream and the currently playing alarm / calm sound.
/// Sounds are addressed by their ids: built-in ids (`chime`, `rain`, …) or
/// imported ones (`custom:<slug>`, resolved through the [`SoundLibrary`]).
/// A missing output device is tolerated: the app simply stays silent.
pub struct Audio {
    /// Kept alive for as long as the app runs; dropping it stops the stream.
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    ambient: Option<Sink>,
    ambient_id: Option<String>,
    ambient_auto: bool,
    alarm: Option<Sink>,
    alarm_id: Option<String>,
    volume: f32,
    available: bool,
}

impl Default for Audio {
    fn default() -> Self {
        Self::new()
    }
}

impl Audio {
    pub fn new() -> Self {
        match OutputStream::try_default() {
            Ok((stream, handle)) => Self {
                _stream: Some(stream),
                handle: Some(handle),
                ambient: None,
                ambient_id: None,
                ambient_auto: false,
                alarm: None,
                alarm_id: None,
                volume: 0.7,
                available: true,
            },
            Err(_) => Self {
                _stream: None,
                handle: None,
                ambient: None,
                ambient_id: None,
                ambient_auto: false,
                alarm: None,
                alarm_id: None,
                volume: 0.7,
                available: false,
            },
        }
    }

    pub fn available(&self) -> bool {
        self.available
    }

    fn new_sink(&self) -> Option<Sink> {
        let handle = self.handle.as_ref()?;
        let sink = Sink::try_new(handle).ok()?;
        sink.set_volume(self.volume);
        Some(sink)
    }

    /// Updates the playback volume (0.0 - 1.0) for anything currently playing.
    pub fn set_volume(&mut self, vol: f32) {
        let vol = vol.clamp(0.0, 1.0);
        if (vol - self.volume).abs() < 0.001 {
            return;
        }
        self.volume = vol;
        if let Some(sink) = &self.alarm {
            sink.set_volume(vol);
        }
        if let Some(sink) = &self.ambient {
            sink.set_volume(vol);
        }
    }

    /// Ringtone currently sounding (preview or session-end alert), by id.
    pub fn alarm_playing(&self) -> Option<String> {
        self.alarm_id.clone()
    }

    /// Calm sound currently looping, if any, by id.
    pub fn calm_playing(&self) -> Option<String> {
        self.ambient_id.clone()
    }

    /// True while anything is audible (used to keep the UI animated).
    pub fn is_active(&self) -> bool {
        self.alarm.is_some() || self.ambient.is_some()
    }

    /// Plays a ringtone once at `volume` (0.0 - 1.0), replacing any alarm already
    /// sounding. Returns `false` when the id is unknown, its file unreadable or
    /// no output device is available.
    pub fn play_alarm(&mut self, id: &str, volume: f32, lib: &SoundLibrary) -> bool {
        self.stop_alarm();
        self.volume = volume.clamp(0.0, 1.0);
        let Some(samples) = alarm_samples(id, lib) else {
            return false;
        };
        let Some(sink) = self.new_sink() else {
            return false;
        };
        sink.append(SamplesBuffer::new(1, SAMPLE_RATE, (*samples).clone()));
        self.alarm = Some(sink);
        self.alarm_id = Some(id.to_owned());
        true
    }

    pub fn stop_alarm(&mut self) {
        if let Some(sink) = self.alarm.take() {
            sink.stop();
        }
        self.alarm_id = None;
    }

    /// Listen / stop preview for a ringtone. Returns `true` while it plays.
    pub fn toggle_alarm(&mut self, id: &str, volume: f32, lib: &SoundLibrary) -> bool {
        if self.alarm_id.as_deref() == Some(id) && self.alarm.is_some() {
            self.stop_alarm();
            false
        } else {
            self.play_alarm(id, volume, lib)
        }
    }

    /// Starts looping a calm sound at `volume` (0.0 - 1.0). `auto` marks it as
    /// started automatically with a focus session (so it stops when focus ends).
    pub fn play_calm(&mut self, id: &str, volume: f32, auto: bool, lib: &SoundLibrary) -> bool {
        self.stop_calm();
        self.volume = volume.clamp(0.0, 1.0);
        let Some(samples) = calm_samples(id, lib) else {
            return false;
        };
        let Some(sink) = self.new_sink() else {
            return false;
        };
        sink.append(LoopSource {
            data: samples,
            pos: 0,
        });
        self.ambient = Some(sink);
        self.ambient_id = Some(id.to_owned());
        self.ambient_auto = auto;
        true
    }

    pub fn stop_calm(&mut self) {
        if let Some(sink) = self.ambient.take() {
            sink.stop();
        }
        self.ambient_id = None;
        self.ambient_auto = false;
    }

    /// Stops the calm sound only if it was started by focus auto-play.
    pub fn stop_auto_calm(&mut self) {
        if self.ambient_auto && self.ambient.is_some() {
            self.stop_calm();
        }
    }

    /// Play / stop toggle for a calm sound (manual, so it loops until stopped).
    /// Returns `true` while it plays.
    pub fn toggle_calm(&mut self, id: &str, volume: f32, lib: &SoundLibrary) -> bool {
        if self.ambient_id.as_deref() == Some(id) && self.ambient.is_some() {
            self.stop_calm();
            false
        } else {
            self.play_calm(id, volume, false, lib)
        }
    }

    pub fn stop_all(&mut self) {
        self.stop_alarm();
        self.stop_calm();
    }

    /// Housekeeping called every frame: forgets sounds that finished on their own.
    pub fn tick(&mut self) {
        if let Some(sink) = &self.alarm {
            if sink.empty() {
                self.alarm = None;
                self.alarm_id = None;
            }
        }
        if let Some(sink) = &self.ambient {
            if sink.empty() {
                self.ambient = None;
                self.ambient_id = None;
                self.ambient_auto = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_ids_round_trip() {
        for a in Alarm::ALL {
            assert_eq!(Alarm::from_id(a.id()), Some(a));
            assert!(!a.name().is_empty() && !a.desc().is_empty());
        }
        for c in Calm::ALL {
            assert_eq!(Calm::from_id(c.id()), Some(c));
            assert!(!c.name().is_empty() && !c.desc().is_empty());
        }
        assert_eq!(Alarm::from_id("nope"), None);
        assert_eq!(Calm::from_id("nope"), None);
        let mut ids: Vec<&str> = Alarm::ALL.iter().map(|a| a.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), Alarm::ALL.len());
        let mut ids: Vec<&str> = Calm::ALL.iter().map(|c| c.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), Calm::ALL.len());

        // ALL is exactly CLASSIC followed by the Focus To-Do set.
        let joined: Vec<Alarm> = Alarm::CLASSIC.into_iter().chain(Alarm::FOCUS_TODO).collect();
        assert_eq!(joined, Alarm::ALL.to_vec());
        let joined: Vec<Calm> = Calm::CLASSIC.into_iter().chain(Calm::FOCUS_TODO).collect();
        assert_eq!(joined, Calm::ALL.to_vec());
        assert_eq!(Alarm::CLASSIC.len(), 6);
        assert_eq!(Calm::CLASSIC.len(), 6);
        assert_eq!(Alarm::FOCUS_TODO.len(), 27);
        assert_eq!(Calm::FOCUS_TODO.len(), 15);
        // The classic ids the app has always used stay unchanged.
        for (a, id) in Alarm::CLASSIC.iter().zip(["chime", "bell", "digital", "marimba", "harp", "gong"]) {
            assert_eq!(a.id(), id);
        }
        for (c, id) in Calm::CLASSIC.iter().zip(["rain", "ocean", "brook", "bowl", "pad", "brown"]) {
            assert_eq!(c.id(), id);
        }
    }

    #[test]
    fn official_assets_match_catalog() {
        assert_eq!(OFFICIAL_ALARMS.len(), Alarm::FOCUS_TODO.len());
        for alarm in Alarm::FOCUS_TODO {
            let asset = official_alarm_asset(alarm.id()).expect("official ringtone asset");
            assert_eq!(asset.name, alarm.name());
            assert_eq!(asset.desc, alarm.desc());
            assert_eq!(&asset.bytes[..4], b"OggS", "{} is not an OGG file", alarm.id());
            assert!(!asset.bytes.is_empty());
        }
        assert_eq!(OFFICIAL_CALMS.len(), Calm::FOCUS_TODO.len());
        for calm in Calm::FOCUS_TODO {
            let asset = official_calm_asset(calm.id()).expect("official calm asset");
            assert_eq!(asset.name, calm.name());
            assert_eq!(asset.desc, calm.desc());
            assert_eq!(&asset.bytes[..4], b"OggS", "{} is not an OGG file", calm.id());
            assert!(!asset.bytes.is_empty());
        }
        // No orphan assets and no overlap with the classic ids.
        let mut ids: Vec<&str> = OFFICIAL_ALARMS.iter().map(|a| a.id).collect();
        ids.extend(OFFICIAL_CALMS.iter().map(|c| c.id));
        ids.extend(Alarm::CLASSIC.iter().map(|a| a.id()));
        ids.extend(Calm::CLASSIC.iter().map(|c| c.id()));
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total, "every built-in id must be unique");
    }

    #[test]
    fn alarms_are_finite_and_normalised() {
        for a in Alarm::ALL {
            let s = a.samples();
            assert!(s.len() > (0.45 * SR) as usize, "{} is too short", a.name());
            assert!(
                s.len() <= (9.0 * SR) as usize,
                "{} is too long: {:.2} s",
                a.name(),
                s.len() as f32 / SR
            );
            assert!(s.iter().all(|v| v.is_finite()), "{} has non-finite samples", a.name());
            let peak = s.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
            // Bell-like tones are peak-normalised; the nearly continuous Digital
            // Beep is RMS-normalised instead, so it peaks a little lower. The
            // official ringtones are peak-normalised to 0.82.
            assert!((0.3..=0.9).contains(&peak), "{} peak {peak}", a.name());
            let rms = (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
            assert!(rms >= 0.03, "{} rms {rms}", a.name());
            // Edges must be silent so playback never clicks.
            assert!(s[0].abs() < 1e-4 && s[s.len() - 1].abs() < 1e-4, "{} edge click", a.name());
        }
        // The classics keep their original 1.4 - 4.6 s range.
        for a in Alarm::CLASSIC {
            let n = a.samples().len();
            assert!(n >= (1.4 * SR) as usize && n <= (4.6 * SR) as usize, "{} length {n}", a.name());
        }
    }

    #[test]
    #[ignore]
    fn profile_sounds() {
        let rms = |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32).sqrt();
        let zc = |s: &[f32]| {
            s.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count() as f32
                / (s.len() as f32 / SR)
                / 2.0
        };
        for a in Alarm::ALL {
            let s = a.samples();
            let win = (SR * 0.25) as usize;
            let env: Vec<String> = s.chunks(win).map(|c| format!("{:.2}", rms(c))).collect();
            let peak = s.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
            println!(
                "ALARM {:<13} dur={:.2}s peak={:.2} rms={:.3} zc={:.0}Hz env(0.25s)=[{}]",
                a.name(),
                s.len() as f32 / SR,
                peak,
                rms(&s),
                zc(&s),
                env.join(" ")
            );
        }
        for c in Calm::ALL {
            let s = c.samples();
            let win = (SR * 2.0) as usize;
            let env: Vec<String> = s.chunks(win).map(|ch| format!("{:.2}", rms(ch))).collect();
            let peak = s.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
            println!(
                "CALM  {:<13} dur={:.2}s peak={:.2} rms={:.3} zc={:.0}Hz env(2s)=[{}]",
                c.name(),
                s.len() as f32 / SR,
                peak,
                rms(&s),
                zc(&s),
                env.join(" ")
            );
        }
    }

    /// Exercises the real output device (ignored by default because it needs
    /// speakers/headphones and takes about four seconds).
    #[test]
    #[ignore = "needs an audio output device"]
    fn audio_engine_loops_calm_and_finishes_alarm() {
        let mut audio = Audio::new();
        if !audio.available() {
            eprintln!("no audio output device available - skipping playback check");
            return;
        }
        let lib = SoundLibrary::load_from(std::env::temp_dir().join("rtd_sound_engine_test_empty"));
        audio.play_calm("brook", 0.5, false, &lib);
        assert_eq!(audio.calm_playing().as_deref(), Some("brook"));
        assert!(audio.is_active());
        std::thread::sleep(Duration::from_millis(400));
        audio.tick();
        assert_eq!(audio.calm_playing().as_deref(), Some("brook"), "calm loop must not end");
        assert!(audio.play_alarm("chime", 0.5, &lib));
        assert_eq!(audio.alarm_playing().as_deref(), Some("chime"));
        std::thread::sleep(Duration::from_millis(3600));
        audio.tick();
        assert_eq!(audio.alarm_playing(), None, "ringtone should finish on its own");
        assert_eq!(
            audio.calm_playing().as_deref(),
            Some("brook"),
            "calm loop keeps playing under the ringtone"
        );
        // Unknown ids never start a sound.
        assert!(!audio.play_alarm("custom:missing", 0.5, &lib));
        assert!(!audio.play_calm("nope", 0.5, true, &lib));
        assert!(!audio.is_active());
    }

    /// Imported clips go through the same decoder as the embedded recordings:
    /// a calm clip must loop seamlessly, a ringtone must end on a silent tail.
    #[test]
    fn custom_imported_ogg_is_processed_and_cached() {
        use crate::library::{NewSound, SoundSource};
        let dir = std::env::temp_dir().join(format!("rtd_sound_custom_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut lib = SoundLibrary::load_from(dir.join("sounds"));

        // Reuse the embedded rain recording as if it had been imported twice.
        let tmp_calm = dir.join("calm.ogg");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&tmp_calm, RAIN_OGG).unwrap();
        let calm = lib
            .add_import(
                NewSound {
                    name: "My rain".to_owned(),
                    kind: SoundKind::Calm,
                    duration_ms: 45_000,
                    crossfade_ms: 3000,
                    clip_start_s: 0.0,
                    clip_end_s: 45.0,
                    source: SoundSource::file(std::path::Path::new("rain.ogg")),
                },
                &tmp_calm,
                1,
            )
            .unwrap();
        let first = custom_samples(&lib, lib.get(&calm.id).unwrap()).expect("calm clip decodes");
        let second = custom_samples(&lib, lib.get(&calm.id).unwrap()).expect("cache hit");
        assert!(Arc::ptr_eq(&first, &second), "second load must come from the cache");
        assert!(first.len() > 5 * SAMPLE_RATE as usize);
        assert!(first.iter().all(|v| v.is_finite()));
        let peak = first.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        let rms = (first.iter().map(|v| v * v).sum::<f32>() / first.len() as f32).sqrt();
        assert!(peak <= 0.85, "custom calm peak {peak}");
        assert!((0.04..=0.16).contains(&rms), "custom calm rms {rms}");
        let mid = first.len() / 2;
        let mean_step = (mid..mid + 20_000)
            .map(|i| (first[i + 1] - first[i]).abs())
            .sum::<f32>()
            / 20_000.0;
        let seam = (first[0] - first[first.len() - 1]).abs();
        assert!(seam <= mean_step * 10.0 + 1e-3, "custom calm seam {seam} vs {mean_step}");

        // The same OGG imported as a ringtone: finite, peak-matched, silent tail.
        let tmp_ring = dir.join("ring.ogg");
        std::fs::write(&tmp_ring, RAIN_OGG).unwrap();
        let ring = lib
            .add_import(
                NewSound {
                    name: "Rain ring".to_owned(),
                    kind: SoundKind::Alarm,
                    duration_ms: 5_000,
                    crossfade_ms: 3000,
                    clip_start_s: 0.0,
                    clip_end_s: 5.0,
                    source: SoundSource::file(std::path::Path::new("rain.ogg")),
                },
                &tmp_ring,
                2,
            )
            .unwrap();
        assert_eq!(ring.crossfade_ms, 0, "ringtones never loop");
        let samples = custom_samples(&lib, lib.get(&ring.id).unwrap()).expect("ringtone decodes");
        assert!(samples.iter().all(|v| v.is_finite()));
        let peak = samples.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!((peak - 0.82).abs() < 0.01, "ringtone peak {peak}");
        let last = *samples.last().unwrap();
        assert!(last.abs() < 1e-4, "ringtone must end silently, got {last}");
        let tail_start = samples.len() - (0.1 * SR) as usize;
        let tail_rms = (samples[tail_start..].iter().map(|v| v * v).sum::<f32>()
            / (samples.len() - tail_start) as f32)
            .sqrt();
        assert!(tail_rms < 0.05, "ringtone tail should have faded out, rms {tail_rms}");
        // Wrong kind lookups are refused.
        assert!(alarm_samples(&calm.id, &lib).is_none());
        assert!(calm_samples(&ring.id, &lib).is_none());
        assert!(alarm_samples(&Alarm::Gong.id(), &lib).is_some());
        assert!(calm_samples(&Calm::Pad.id(), &lib).is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn assert_calm_sane(c: Calm) {
        let s = c.samples();
        assert!(s.len() > 5 * SAMPLE_RATE as usize, "{} is too short", c.name());
        assert!(s.iter().all(|v| v.is_finite()), "{} has non-finite samples", c.name());
        let peak = s.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        let rms = (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
        assert!(peak <= 0.85, "{} peak {peak}", c.name());
        assert!((0.04..=0.16).contains(&rms), "{} rms {rms}", c.name());
        // The jump across the loop point should look like any other step.
        let mid = s.len() / 2;
        let mean_step = (mid..mid + 20_000)
            .map(|i| (s[i + 1] - s[i]).abs())
            .sum::<f32>()
            / 20_000.0;
        let seam = (s[0] - s[s.len() - 1]).abs();
        assert!(
            seam <= mean_step * 10.0 + 1e-3,
            "{} seam jump {seam} vs mean step {mean_step}",
            c.name()
        );
    }

    #[test]
    fn calm_loops_are_sane_and_seamless() {
        for c in Calm::CLASSIC {
            assert_calm_sane(c);
        }
    }

    /// The two shortest official loops keep the fast test suite quick; every
    /// official loop is exercised by the ignored test below.
    #[test]
    fn official_short_calm_loops_are_sane_and_seamless() {
        for c in [Calm::FtTicking, Calm::FtMetronome] {
            assert_calm_sane(c);
        }
        // Re-requesting is served from the cache.
        assert!(Arc::ptr_eq(&Calm::FtTicking.samples(), &Calm::FtTicking.samples()));
    }

    #[test]
    #[ignore = "decodes all official Focus To-Do calm loops (about 27 minutes of audio)"]
    fn official_calm_loops_all_decode_and_loop_cleanly() {
        for c in Calm::FOCUS_TODO {
            assert_calm_sane(c);
        }
        for a in Alarm::FOCUS_TODO {
            let s = a.samples();
            let n = s.len() as f32 / SR;
            assert!(n > 0.45 && n < 9.0, "{} length {n}", a.name());
        }
    }
}
