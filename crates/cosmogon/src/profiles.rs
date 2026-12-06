//! Local profiles: several people (or one person with several roles) share a machine, each
//! with their own sandbox library, research workspace and guidance level. Profiles live under
//! `<data>/profiles/<id>/profile.json`. The original single profile keeps the id `local`, so
//! libraries created before profiles existed stay where they are.
//!
//! An optional PIN is stored only as an Argon2id PHC hash. It keeps a sibling from opening your
//! profile in the app; it does not encrypt files, which anyone with disk access can still read.

use std::path::{Path, PathBuf};
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use crate::research_workspace::Guidance;

pub const LEGACY_ID: &str = "local";
const LEGACY_NAME: &str = "Local profile";

static ACTIVE: RwLock<String> = RwLock::new(String::new());

/// Accent swatches a profile can pick; index stored in `Profile::color`.
pub const COLORS: [[u8; 3]; 6] = [[232, 176, 75], [226, 92, 64], [120, 200, 150], [110, 170, 235], [190, 140, 230], [230, 225, 210]];

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub id: String,
    pub display_name: String,
    pub created_unix: u64,
    #[serde(default)]
    pub level: Guidance,
    #[serde(default)]
    pub color: u8,
    #[serde(default)]
    pub pin_hash: Option<String>,
    #[serde(default)]
    pub last_used_unix: u64,
    /// False until the person has named the profile or chosen to skip; drives the first-run welcome.
    #[serde(default)]
    pub onboarded: bool,
}

impl Profile {
    pub fn color32(&self) -> [u8; 3] {
        COLORS[self.color as usize % COLORS.len()]
    }
    pub fn initial(&self) -> String {
        self.display_name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into())
    }
    pub fn locked(&self) -> bool {
        self.pin_hash.is_some()
    }
}

pub fn active_id() -> String {
    let id = ACTIVE.read().map(|s| s.clone()).unwrap_or_default();
    if id.is_empty() { LEGACY_ID.into() } else { id }
}

fn set_active_id(id: &str) {
    if let Ok(mut a) = ACTIVE.write() {
        *a = id.into();
    }
}

pub fn profiles_root(data: &Path) -> PathBuf {
    data.join("profiles")
}

fn profile_path(data: &Path, id: &str) -> PathBuf {
    profiles_root(data).join(id).join("profile.json")
}

fn write(data: &Path, p: &Profile) -> Result<(), String> {
    let path = profile_path(data, &p.id);
    std::fs::create_dir_all(path.parent().ok_or("Invalid profile folder")?).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(p).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 48 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Every profile, most recently used first. The legacy profile is created if missing.
pub fn list(data: &Path) -> Vec<Profile> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(profiles_root(data)) {
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().to_string();
            if !valid_id(&id) {
                continue;
            }
            if let Some(p) = std::fs::read_to_string(profile_path(data, &id)).ok().and_then(|s| serde_json::from_str::<Profile>(&s).ok()) {
                if p.id == id {
                    out.push(p);
                }
            }
        }
    }
    if !out.iter().any(|p| p.id == LEGACY_ID) {
        let p = Profile { id: LEGACY_ID.into(), display_name: LEGACY_NAME.into(), created_unix: crate::persistence::now_unix(), ..Default::default() };
        let _ = write(data, &p);
        out.push(p);
    }
    out.sort_by(|a, b| b.last_used_unix.cmp(&a.last_used_unix).then(a.created_unix.cmp(&b.created_unix)));
    out
}

pub fn validate_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Give the profile a name.".into());
    }
    if name.chars().count() > 32 {
        return Err("Keep the name to 32 characters.".into());
    }
    if name.chars().any(char::is_control) {
        return Err("The name contains a control character.".into());
    }
    Ok(name.to_string())
}

pub fn validate_pin(pin: &str) -> Result<(), String> {
    if (4..=8).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit()) {
        Ok(())
    } else {
        Err("A PIN is 4 to 8 digits.".into())
    }
}

fn hash_pin(pin: &str) -> Result<String, String> {
    use argon2::password_hash::{rand_core::OsRng, PasswordHasher, SaltString};
    let salt = SaltString::generate(&mut OsRng);
    argon2::Argon2::default().hash_password(pin.as_bytes(), &salt).map(|h| h.to_string()).map_err(|e| e.to_string())
}

pub fn verify_pin(p: &Profile, pin: &str) -> bool {
    use argon2::password_hash::{PasswordHash, PasswordVerifier};
    let Some(stored) = &p.pin_hash else { return true };
    PasswordHash::new(stored).is_ok_and(|h| argon2::Argon2::default().verify_password(pin.as_bytes(), &h).is_ok())
}

fn slug(name: &str) -> String {
    let mut s: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    let s = s.trim_matches('-');
    let s: String = s.chars().take(24).collect();
    if s.is_empty() { "profile".into() } else { s }
}

pub fn create(data: &Path, name: &str, level: Guidance, color: u8, pin: Option<&str>) -> Result<Profile, String> {
    let name = validate_name(name)?;
    let pin_hash = match pin.filter(|p| !p.is_empty()) {
        Some(p) => {
            validate_pin(p)?;
            Some(hash_pin(p)?)
        }
        None => None,
    };
    let base = slug(&name);
    let existing = list(data);
    let id = (0..)
        .map(|n| if n == 0 { base.clone() } else { format!("{base}-{n}") })
        .find(|id| id != LEGACY_ID && !existing.iter().any(|p| &p.id == id))
        .unwrap_or(base);
    let now = crate::persistence::now_unix();
    let p = Profile { id, display_name: name, created_unix: now, level, color: color % COLORS.len() as u8, pin_hash, last_used_unix: now, onboarded: true };
    write(data, &p)?;
    Ok(p)
}

pub enum PinChange {
    Keep,
    Clear,
    Set(String),
}

/// Rename, change level/colour, or set/clear the PIN of an existing profile.
pub fn update(data: &Path, p: &Profile, name: &str, level: Guidance, color: u8, pin: PinChange) -> Result<Profile, String> {
    let mut next = p.clone();
    next.display_name = validate_name(name)?;
    next.level = level;
    next.color = color % COLORS.len() as u8;
    next.onboarded = true;
    match pin {
        PinChange::Keep => {}
        PinChange::Clear => next.pin_hash = None,
        PinChange::Set(pin) => {
            validate_pin(&pin)?;
            next.pin_hash = Some(hash_pin(&pin)?);
        }
    }
    write(data, &next)?;
    Ok(next)
}

/// Make `p` the active profile: later `persistence::profile_dir()` calls resolve to it.
pub fn activate(data: &Path, p: &Profile) -> Profile {
    let mut p = p.clone();
    p.last_used_unix = crate::persistence::now_unix();
    let _ = write(data, &p);
    set_active_id(&p.id);
    p
}

/// Should the app ask who is using it before showing HOME?
pub fn needs_picker(all: &[Profile]) -> bool {
    all.len() > 1 || all.iter().any(|p| p.locked() || !p.onboarded)
}

/// A per-profile file. The legacy profile keeps its historical location in the data folder.
pub fn profile_file(data: &Path, name: &str) -> PathBuf {
    let id = active_id();
    if id == LEGACY_ID { data.join(name) } else { profiles_root(data).join(id).join(name) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cosmogon-profiles-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn legacy_profile_is_created_and_listed() {
        let d = temp("legacy");
        let all = list(&d);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, LEGACY_ID);
        assert!(needs_picker(&all), "an unnamed legacy profile gets the first-run welcome");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn create_makes_unique_ids_and_hashes_pins() {
        let d = temp("create");
        let a = create(&d, "Ada Lovelace", Guidance::Research, 2, Some("2468")).unwrap();
        let b = create(&d, "Ada  Lovelace!", Guidance::Explore, 0, None).unwrap();
        assert_eq!(a.id, "ada-lovelace");
        assert_eq!(b.id, "ada-lovelace-1");
        let stored = a.pin_hash.clone().unwrap();
        assert!(stored.starts_with("$argon2id$") && !stored.contains("2468"));
        assert!(verify_pin(&a, "2468"));
        assert!(!verify_pin(&a, "1357"));
        assert!(verify_pin(&b, ""), "an unlocked profile needs no PIN");
        assert_eq!(list(&d).len(), 3);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rejects_bad_input() {
        let d = temp("bad");
        assert!(create(&d, "   ", Guidance::Learn, 0, None).is_err());
        assert!(create(&d, "Kid", Guidance::Learn, 0, Some("12")).is_err());
        assert!(create(&d, "Kid", Guidance::Learn, 0, Some("12ab")).is_err());
        assert!(create(&d, &"x".repeat(40), Guidance::Learn, 0, None).is_err());
        assert_eq!(slug("../../etc"), "etc");
        assert!(!valid_id("../x") && !valid_id("A") && valid_id("a-1"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn update_changes_and_clears_pin() {
        let d = temp("update");
        let a = create(&d, "Sam", Guidance::Learn, 0, Some("1234")).unwrap();
        let b = update(&d, &a, "Samira", Guidance::Research, 3, PinChange::Clear).unwrap();
        assert_eq!((b.display_name.as_str(), b.level, b.color, b.pin_hash.is_none()), ("Samira", Guidance::Research, 3, true));
        let c = update(&d, &b, "Samira", Guidance::Research, 3, PinChange::Set("98765".into())).unwrap();
        assert!(verify_pin(&c, "98765"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
