//! Library of user-imported ringtones and calm sounds.
//!
//! Files live in `%APPDATA%\Rust-To-Do\sounds\`:
//! - `library.json` — metadata for every imported sound (rewritten atomically),
//! - `custom_<slug>.ogg` — mono 44.1 kHz OGG Vorbis clips produced by the importer.
//!
//! Built-in sounds (`chime`, `rain`, …) are not stored here; imported ones get
//! ids of the form `custom:<slug>`. `state.json` keeps referring to sounds by
//! id, so adding or removing an imported sound never needs a migration.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model;

pub const CUSTOM_PREFIX: &str = "custom:";
pub const MAX_NAME_CHARS: usize = 48;

/// What a sound can be used for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundKind {
    /// Session-end ringtone, played once.
    Alarm,
    /// Calm looping sound played while focusing.
    Calm,
}

impl SoundKind {
    #[cfg(test)]
    pub const ALL: [SoundKind; 2] = [SoundKind::Alarm, SoundKind::Calm];

    pub fn id(self) -> &'static str {
        match self {
            SoundKind::Alarm => "alarm",
            SoundKind::Calm => "calm",
        }
    }

    #[cfg(test)]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }

    /// Singular noun used in UI sentences ("Ringtone", "Calm sound").
    pub fn label(self) -> &'static str {
        match self {
            SoundKind::Alarm => "ringtone",
            SoundKind::Calm => "calm sound",
        }
    }


    /// Shortest clip the importer accepts, in seconds.
    pub fn min_secs(self) -> f64 {
        match self {
            SoundKind::Alarm => 1.0,
            SoundKind::Calm => 10.0,
        }
    }

    /// Longest clip the importer accepts, in seconds (2 min for calm sounds).
    pub fn max_secs(self) -> f64 {
        match self {
            SoundKind::Alarm => 15.0,
            SoundKind::Calm => 120.0,
        }
    }

    /// Length prefilled in the import dialog when a source is probed.
    pub fn default_clip_secs(self) -> f64 {
        match self {
            SoundKind::Alarm => 15.0,
            SoundKind::Calm => 60.0,
        }
    }
}

/// Where an imported sound came from.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundSource {
    /// `"youtube"` or `"file"`.
    pub kind: String,
    /// Link of the YouTube video (empty for local files).
    pub url: String,
    /// Video title and channel, or the original file name.
    pub origin: String,
}

impl SoundSource {
    pub fn youtube(url: &str, origin: &str) -> Self {
        Self {
            kind: "youtube".to_owned(),
            url: url.to_owned(),
            origin: origin.to_owned(),
        }
    }

    pub fn file(path: &Path) -> Self {
        let origin = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Self {
            kind: "file".to_owned(),
            url: String::new(),
            origin,
        }
    }

    pub fn label(&self) -> &'static str {
        match self.kind.as_str() {
            "youtube" => "YouTube",
            "file" => "File",
            _ => "Imported",
        }
    }
}

/// Metadata of one imported sound (`sounds/library.json`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomSound {
    /// `custom:<slug>`.
    pub id: String,
    /// Display name chosen by the user.
    pub name: String,
    pub kind: SoundKind,
    /// File name inside the sounds folder.
    pub file: String,
    /// Length of the stored clip.
    pub duration_ms: u32,
    /// Loop crossfade used at load time (calm sounds only).
    pub crossfade_ms: u32,
    /// Start of the excerpt in the source, in seconds.
    pub clip_start_s: f64,
    /// End of the excerpt in the source, in seconds.
    pub clip_end_s: f64,
    #[serde(default)]
    pub source: SoundSource,
    /// Creation time (ms since the Unix epoch); also disambiguates cache entries.
    #[serde(default)]
    pub created: u64,
}

impl CustomSound {
    pub fn seconds(&self) -> f64 {
        self.duration_ms as f64 / 1000.0
    }

    /// Secondary line shown under the name in Settings, e.g. `Custom · 1:00 · YouTube`.
    pub fn summary(&self) -> String {
        format!("Custom · {} · {}", fmt_time(self.seconds()), self.source.label())
    }

    /// Key for the in-memory sample cache.
    pub fn cache_key(&self, kind: SoundKind) -> String {
        format!("{}|{}|{}", kind.id(), self.id, self.created)
    }
}

/// Data needed to add a freshly imported clip to the library.
#[derive(Clone, Debug)]
pub struct NewSound {
    pub name: String,
    pub kind: SoundKind,
    pub duration_ms: u32,
    pub crossfade_ms: u32,
    pub clip_start_s: f64,
    pub clip_end_s: f64,
    pub source: SoundSource,
}

/// The imported-sound library. Only imported sounds live here; built-in
/// sounds stay in `sound.rs`.
pub struct SoundLibrary {
    dir: PathBuf,
    sounds: Vec<CustomSound>,
    warnings: Vec<String>,
}

impl SoundLibrary {
    pub fn default_dir() -> PathBuf {
        model::data_dir().join("sounds")
    }

    /// Loads `%APPDATA%\Rust-To-Do\sounds\library.json`, dropping entries whose
    /// audio file is missing or invalid (with a warning shown once at startup).
    pub fn load() -> Self {
        Self::load_from(Self::default_dir())
    }

    pub fn load_from(dir: PathBuf) -> Self {
        let mut lib = Self {
            dir,
            sounds: Vec::new(),
            warnings: Vec::new(),
        };
        let raw = match fs::read_to_string(lib.index_file()) {
            Ok(raw) => raw,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return lib,
            Err(err) => {
                lib.warnings
                    .push(format!("Could not read your imported sounds: {err}"));
                return lib;
            }
        };
        let parsed: Vec<CustomSound> = match serde_json::from_str(&raw) {
            Ok(parsed) => parsed,
            Err(err) => {
                lib.warnings.push(format!(
                    "The imported-sounds list was damaged and has been ignored ({err})."
                ));
                return lib;
            }
        };
        let mut dropped = false;
        for sound in parsed {
            let slug = sound.id.strip_prefix(CUSTOM_PREFIX).unwrap_or("");
            let valid_id = !slug.is_empty()
                && slug
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            let valid_file = !sound.file.is_empty()
                && !sound.file.contains(['/', '\\', ':'])
                && !sound.file.contains("..");
            if !valid_id || !valid_file || lib.sounds.iter().any(|s| s.id == sound.id) {
                dropped = true;
                continue;
            }
            if !lib.dir.join(&sound.file).is_file() {
                dropped = true;
                lib.warnings.push(format!(
                    "The audio file for “{}” is missing, so it was removed from your sounds.",
                    sound.name
                ));
                continue;
            }
            lib.sounds.push(sound);
        }
        if dropped {
            let _ = lib.save();
        }
        lib
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }


    pub fn index_file(&self) -> PathBuf {
        self.dir.join("library.json")
    }

    pub fn all(&self) -> &[CustomSound] {
        &self.sounds
    }

    pub fn is_empty(&self) -> bool {
        self.all().is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&CustomSound> {
        self.all().iter().find(|s| s.id == id)
    }

    pub fn by_kind(&self, kind: SoundKind) -> Vec<&CustomSound> {
        self.all().iter().filter(|s| s.kind == kind).collect()
    }

    pub fn count(&self, kind: SoundKind) -> usize {
        self.all().iter().filter(|s| s.kind == kind).count()
    }

    pub fn path_of(&self, sound: &CustomSound) -> PathBuf {
        self.dir.join(&sound.file)
    }

    /// Writes `library.json` atomically (temp file + rename).
    pub fn save(&self) -> Result<(), String> {
        fs::create_dir_all(&self.dir)
            .map_err(|e| format!("Could not create the sounds folder: {e}"))?;
        let json = serde_json::to_string_pretty(&self.sounds).map_err(|e| e.to_string())?;
        let tmp = self.dir.join("library.json.tmp");
        fs::write(&tmp, json).map_err(|e| format!("Could not save the sound library: {e}"))?;
        fs::rename(&tmp, self.index_file()).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("Could not save the sound library: {e}")
        })
    }

    /// Moves a finished clip (`tmp_ogg`) into the library, assigning a unique
    /// id and file name derived from `new.name`.
    pub fn add_import(
        &mut self,
        new: NewSound,
        tmp_ogg: &Path,
        created_ms: u64,
    ) -> Result<CustomSound, String> {
        let name = validate_name(&new.name)?;
        fs::create_dir_all(&self.dir)
            .map_err(|e| format!("Could not create the sounds folder: {e}"))?;
        let slug = self.unique_slug(&name);
        let id = format!("{CUSTOM_PREFIX}{slug}");
        let file = format!("custom_{slug}.ogg");
        let dest = self.dir.join(&file);
        if fs::rename(tmp_ogg, &dest).is_err() {
            // Fall back to a copy (for example when the temp folder is on
            // another drive), then remove the temporary clip.
            fs::copy(tmp_ogg, &dest)
                .map_err(|e| format!("Could not store the sound file: {e}"))?;
            let _ = fs::remove_file(tmp_ogg);
        }
        let sound = CustomSound {
            id,
            name,
            kind: new.kind,
            file,
            duration_ms: new.duration_ms.max(1),
            crossfade_ms: if new.kind == SoundKind::Calm {
                new.crossfade_ms.min(new.duration_ms / 2)
            } else {
                0
            },
            clip_start_s: new.clip_start_s,
            clip_end_s: new.clip_end_s,
            source: new.source,
            created: created_ms,
        };
        self.sounds.push(sound.clone());
        if let Err(err) = self.save() {
            self.sounds.pop();
            let _ = fs::remove_file(&dest);
            return Err(err);
        }
        Ok(sound)
    }

    /// Renames an imported sound; returns the cleaned-up name.
    pub fn rename(&mut self, id: &str, new_name: &str) -> Result<String, String> {
        let name = validate_name(new_name)?;
        let Some(idx) = self.sounds.iter().position(|s| s.id == id) else {
            return Err("That sound is no longer in your library.".to_owned());
        };
        let old = self.sounds[idx].name.clone();
        self.sounds[idx].name = name.clone();
        if let Err(err) = self.save() {
            self.sounds[idx].name = old;
            return Err(err);
        }
        Ok(name)
    }

    /// Removes an imported sound and deletes its audio file.
    pub fn remove(&mut self, id: &str) -> Result<Option<CustomSound>, String> {
        let Some(idx) = self.sounds.iter().position(|s| s.id == id) else {
            return Ok(None);
        };
        let sound = self.sounds.remove(idx);
        let path = self.dir.join(&sound.file);
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => eprintln!("Rust-To-Do: could not delete {}: {err}", path.display()),
        }
        if let Err(err) = self.save() {
            self.sounds.insert(idx, sound);
            return Err(err);
        }
        Ok(Some(sound))
    }

    /// Removes every imported sound and its file. Returns how many were removed.
    pub fn clear(&mut self) -> Result<usize, String> {
        let removed = std::mem::take(&mut self.sounds);
        let count = removed.len();
        for sound in &removed {
            let _ = fs::remove_file(self.dir.join(&sound.file));
        }
        if let Err(err) = self.save() {
            self.sounds = removed;
            return Err(err);
        }
        Ok(count)
    }

    fn unique_slug(&self, name: &str) -> String {
        let base = slugify(name);
        for n in 1..=999u32 {
            let candidate = if n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            };
            let id = format!("{CUSTOM_PREFIX}{candidate}");
            let file = format!("custom_{candidate}.ogg");
            if self.get(&id).is_none() && !self.dir.join(file).exists() {
                return candidate;
            }
        }
        format!("{base}-{}", model::now_ms().unsigned_abs() % 1_000_000)
    }
}

// ---------------------------------------------------------------------------
// Names, file names and times
// ---------------------------------------------------------------------------

/// Trims and collapses whitespace, limited to [`MAX_NAME_CHARS`] characters.
pub fn clean_name(raw: &str) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(MAX_NAME_CHARS).collect::<String>().trim_end().to_owned()
}

/// Validates a sound name, returning the cleaned version.
pub fn validate_name(raw: &str) -> Result<String, String> {
    let name = clean_name(raw);
    if name.is_empty() {
        Err("Enter a name for the sound.".to_owned())
    } else {
        Ok(name)
    }
}

/// Lower-case ASCII slug used for ids and file names.
pub fn slugify(name: &str) -> String {
    const MAX_SLUG: usize = 32;
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in name.chars() {
        if slug.chars().count() >= MAX_SLUG {
            break;
        }
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        slug.push_str("sound");
    }
    slug
}

/// Formats seconds as `m:ss` (or `h:mm:ss` for an hour or more).
pub fn fmt_time(secs: f64) -> String {
    let total = if secs.is_finite() { secs.max(0.0).round() as u64 } else { 0 };
    if total >= 3600 {
        format!("{}:{:02}:{:02}", total / 3600, (total % 3600) / 60, total % 60)
    } else {
        format!("{}:{:02}", total / 60, total % 60)
    }
}

/// Parses `ss`, `mm:ss` or `hh:mm:ss` (`1:30`, `01:02:03`, `90`, `12.5`).
pub fn parse_time(text: &str) -> Option<f64> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() || t.starts_with('-') || t.starts_with('+') {
        return None;
    }
    let parts: Vec<&str> = t.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let mut total = 0.0_f64;
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            return None;
        }
        let last = i + 1 == parts.len();
        let value: f64 = if last {
            let mut it = part.splitn(2, '.');
            let whole = it.next().unwrap_or("");
            let frac = it.next();
            if whole.is_empty() || !whole.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            if let Some(frac) = frac {
                if frac.is_empty() || !frac.chars().all(|c| c.is_ascii_digit()) {
                    return None;
                }
            }
            part.parse().ok()?
        } else {
            if !part.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let v: f64 = part.parse().ok()?;
            if v >= 60.0 {
                return None;
            }
            v
        };
        if !last && value.fract() != 0.0 {
            return None;
        }
        if last && parts.len() > 1 && value >= 60.0 {
            return None;
        }
        total = total * 60.0 + value;
    }
    if total.is_finite() && total >= 0.0 {
        Some(total)
    } else {
        None
    }
}

/// Checks that `[start_s, end_s]` is a valid excerpt of a source that lasts
/// `duration_s`, respecting the limits of the chosen sound kind.
pub fn validate_range(
    kind: SoundKind,
    start_s: f64,
    end_s: f64,
    duration_s: f64,
) -> Result<(), String> {
    if !start_s.is_finite() || !end_s.is_finite() {
        return Err("Enter Start and End like 0:30 or 1:30.".to_owned());
    }
    if start_s < 0.0 {
        return Err("Start cannot be negative.".to_owned());
    }
    if end_s <= start_s + 0.001 {
        return Err("End must be after Start.".to_owned());
    }
    if end_s > duration_s + 0.25 {
        return Err(format!(
            "End is past the end of the source (it lasts {}).",
            fmt_time(duration_s)
        ));
    }
    let len = end_s - start_s;
    let noun = kind.label();
    if len + 0.001 < kind.min_secs() {
        return Err(format!(
            "Too short: {} — a {noun} needs at least {}.",
            fmt_time(len),
            fmt_time(kind.min_secs())
        ));
    }
    if len > kind.max_secs() + 0.001 {
        return Err(format!(
            "Too long: {} — the maximum for a {noun} is {}.",
            fmt_time(len),
            fmt_time(kind.max_secs())
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("rtd_lib_{}_{}_{}", std::process::id(), tag, n));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn new_sound(name: &str, kind: SoundKind) -> NewSound {
        NewSound {
            name: name.to_owned(),
            kind,
            duration_ms: 60_000,
            crossfade_ms: 3000,
            clip_start_s: 5.0,
            clip_end_s: 65.0,
            source: SoundSource::youtube("https://youtu.be/abc", "Test video — Channel"),
        }
    }

    #[test]
    fn time_parsing_and_formatting() {
        assert_eq!(parse_time("90"), Some(90.0));
        assert_eq!(parse_time("1:30"), Some(90.0));
        assert_eq!(parse_time(" 01:02:03 "), Some(3723.0));
        assert_eq!(parse_time("1:30.5"), Some(90.5));
        assert_eq!(parse_time("0"), Some(0.0));
        assert_eq!(parse_time("1:75"), None);
        assert_eq!(parse_time("75:00"), None);
        assert_eq!(parse_time("1:"), None);
        assert_eq!(parse_time(":30"), None);
        assert_eq!(parse_time("-5"), None);
        assert_eq!(parse_time("abc"), None);
        assert_eq!(parse_time("1:2:3:4"), None);
        assert_eq!(parse_time(""), None);

        assert_eq!(fmt_time(0.0), "0:00");
        assert_eq!(fmt_time(65.0), "1:05");
        assert_eq!(fmt_time(120.0), "2:00");
        assert_eq!(fmt_time(8.0 * 3600.0 + 5.0), "8:00:05");
    }

    #[test]
    fn range_limits_follow_the_sound_kind() {
        // Ringtone: 1-15 s. Calm: 10-120 s.
        assert!(validate_range(SoundKind::Alarm, 0.0, 15.0, 60.0).is_ok());
        assert!(validate_range(SoundKind::Alarm, 0.0, 0.5, 60.0).is_err());
        assert!(validate_range(SoundKind::Alarm, 0.0, 15.5, 60.0).is_err());
        assert!(validate_range(SoundKind::Calm, 0.0, 10.0, 60.0).is_ok());
        assert!(validate_range(SoundKind::Calm, 0.0, 9.5, 60.0).is_err());
        assert!(validate_range(SoundKind::Calm, 0.0, 120.0, 600.0).is_ok());
        assert!(validate_range(SoundKind::Calm, 0.0, 121.0, 600.0).is_err());
        // Bounds of the source.
        assert!(validate_range(SoundKind::Calm, 50.0, 70.0, 60.0).is_err());
        assert!(validate_range(SoundKind::Calm, 60.0, 60.0, 60.0).is_err());
        assert!(validate_range(SoundKind::Calm, -1.0, 20.0, 60.0).is_err());
        assert!(validate_range(SoundKind::Alarm, f64::NAN, 5.0, 60.0).is_err());
        // Error text carries the limits.
        let err = validate_range(SoundKind::Calm, 0.0, 192.0, 600.0).unwrap_err();
        assert!(err.contains("3:12") && err.contains("2:00"), "{err}");
    }

    #[test]
    fn names_and_slugs_are_safe() {
        assert_eq!(clean_name("  Pluie   du   bureau  "), "Pluie du bureau");
        let long = "x".repeat(80);
        assert_eq!(clean_name(&long).chars().count(), MAX_NAME_CHARS);
        assert!(validate_name("   ").is_err());
        assert_eq!(validate_name(" OK ").unwrap(), "OK");
        assert_eq!(slugify("Pluie du bureau"), "pluie-du-bureau");
        assert_eq!(slugify("  Rain!!  (loop)  "), "rain-loop");
        assert_eq!(slugify("雨"), "sound");
        assert_eq!(slugify(""), "sound");
        assert!(slugify(&"a".repeat(80)).len() <= 32);
    }

    #[test]
    fn add_load_remove_round_trip() {
        let dir = temp_dir("lib");
        let mut lib = SoundLibrary::load_from(dir.join("sounds"));
        assert!(lib.is_empty());
        assert!(lib.warnings().is_empty());

        let tmp = dir.join("import_1.ogg");
        fs::write(&tmp, b"fake ogg").unwrap();
        let first = lib.add_import(new_sound("Pluie bureau", SoundKind::Calm), &tmp, 1000).unwrap();
        assert_eq!(first.id, "custom:pluie-bureau");
        assert_eq!(first.file, "custom_pluie-bureau.ogg");
        assert_eq!(first.summary(), "Custom · 1:00 · YouTube");
        assert!(!tmp.exists(), "the temp clip is moved into the library");
        assert!(lib.path_of(&first).is_file());

        // Same name again gets a suffix and a distinct id/file.
        let tmp2 = dir.join("import_2.ogg");
        fs::write(&tmp2, b"fake ogg 2").unwrap();
        let second = lib.add_import(new_sound("Pluie bureau", SoundKind::Calm), &tmp2, 2000).unwrap();
        assert_eq!(second.id, "custom:pluie-bureau-2");
        assert_eq!(second.file, "custom_pluie-bureau-2.ogg");
        assert_ne!(first.cache_key(SoundKind::Calm), second.cache_key(SoundKind::Calm));

        // A ringtone keeps its kind and has no crossfade.
        let tmp3 = dir.join("import_3.ogg");
        fs::write(&tmp3, b"fake ogg 3").unwrap();
        let ring = lib.add_import(new_sound("Sonnerie", SoundKind::Alarm), &tmp3, 3000).unwrap();
        assert_eq!(ring.crossfade_ms, 0);
        assert_eq!(lib.count(SoundKind::Alarm), 1);
        assert_eq!(lib.count(SoundKind::Calm), 2);
        assert_eq!(lib.by_kind(SoundKind::Alarm).len(), 1);

        let again = SoundLibrary::load_from(dir.join("sounds"));
        assert_eq!(again.all().len(), 3);
        assert!(again.warnings().is_empty());
        assert_eq!(again.get("custom:pluie-bureau").unwrap().name, "Pluie bureau");
        assert_eq!(again.get("custom:pluie-bureau").unwrap().source.url, "https://youtu.be/abc");

        // Rename.
        let mut lib = again;
        assert_eq!(lib.rename("custom:pluie-bureau", "  Pluie douce ").unwrap(), "Pluie douce");
        assert!(lib.rename("custom:pluie-bureau", "   ").is_err());
        assert!(lib.rename("custom:missing", "X").is_err());
        let reloaded = SoundLibrary::load_from(dir.join("sounds"));
        assert_eq!(reloaded.get("custom:pluie-bureau").unwrap().name, "Pluie douce");

        // Remove deletes the file.
        let mut lib = reloaded;
        let removed = lib.remove("custom:pluie-bureau").unwrap().unwrap();
        assert_eq!(removed.name, "Pluie douce");
        assert!(!dir.join("sounds").join(&removed.file).exists());
        assert!(lib.get("custom:pluie-bureau").is_none());
        assert!(lib.remove("custom:pluie-bureau").unwrap().is_none());
        // A new sound may reuse the freed slug.
        let tmp4 = dir.join("import_4.ogg");
        fs::write(&tmp4, b"fake ogg 4").unwrap();
        let reuse = lib.add_import(new_sound("Pluie bureau", SoundKind::Calm), &tmp4, 4000).unwrap();
        assert_eq!(reuse.id, "custom:pluie-bureau");
        assert_ne!(reuse.created, first.created);

        // Clear removes everything.
        let count = lib.clear().unwrap();
        assert_eq!(count, 3);
        assert!(lib.is_empty());
        assert!(SoundLibrary::load_from(dir.join("sounds")).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_or_corrupt_entries_are_dropped_with_a_warning() {
        let dir = temp_dir("missing");
        let sounds = dir.join("sounds");
        fs::create_dir_all(&sounds).unwrap();
        fs::write(sounds.join("custom_ok.ogg"), b"ogg").unwrap();
        let entries = r#"[
            {"id":"custom:ok","name":"OK","kind":"calm","file":"custom_ok.ogg","duration_ms":45000,"crossfade_ms":3000,"clip_start_s":0.0,"clip_end_s":45.0},
            {"id":"custom:gone","name":"Gone","kind":"calm","file":"custom_gone.ogg","duration_ms":45000,"crossfade_ms":3000,"clip_start_s":0.0,"clip_end_s":45.0},
            {"id":"weird","name":"Weird","kind":"alarm","file":"x.ogg","duration_ms":5000,"crossfade_ms":0,"clip_start_s":0.0,"clip_end_s":5.0},
            {"id":"custom:ok","name":"Duplicate","kind":"alarm","file":"custom_ok.ogg","duration_ms":5000,"crossfade_ms":0,"clip_start_s":0.0,"clip_end_s":5.0},
            {"id":"custom:traversal","name":"Bad","kind":"alarm","file":"../evil.ogg","duration_ms":5000,"crossfade_ms":0,"clip_start_s":0.0,"clip_end_s":5.0}
        ]"#;
        fs::write(sounds.join("library.json"), entries).unwrap();
        let lib = SoundLibrary::load_from(sounds.clone());
        assert_eq!(lib.all().len(), 1);
        assert_eq!(lib.all()[0].id, "custom:ok");
        assert_eq!(lib.all()[0].name, "OK");
        assert!(lib.all()[0].created == 0, "old entries default missing fields");
        assert_eq!(lib.warnings().len(), 1);
        assert!(lib.warnings()[0].contains("Gone"));
        // The cleaned list is written back.
        let saved = fs::read_to_string(sounds.join("library.json")).unwrap();
        assert!(!saved.contains("Gone") && !saved.contains("weird"));

        // Corrupt JSON is ignored with a warning instead of failing.
        fs::write(sounds.join("library.json"), "{not json").unwrap();
        let broken = SoundLibrary::load_from(sounds.clone());
        assert!(broken.is_empty());
        assert_eq!(broken.warnings().len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_source_keeps_the_original_name() {
        let src = SoundSource::file(Path::new("C:\\Music\\ma pluie.mp3"));
        assert_eq!(src.label(), "File");
        assert_eq!(src.origin, "ma pluie.mp3");
        assert!(src.url.is_empty());
        assert_eq!(SoundKind::from_id("alarm"), Some(SoundKind::Alarm));
        assert_eq!(SoundKind::from_id("calm"), Some(SoundKind::Calm));
        assert_eq!(SoundKind::from_id("nope"), None);
    }
}
