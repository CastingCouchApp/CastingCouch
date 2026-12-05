//! Startup gates compatible with the WPF app: legal consent (SYS2),
//! first-run wizard (SYS1) and installation state / update completion (SYS6).
//! Files live in the data root with the C# names and PascalCase JSON.
use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const LEGAL_CONSENT_FILE: &str = "legal-consent.json";
pub const FIRST_RUN_FILE: &str = "first-run.json";
pub const INSTALLATION_STATE_FILE: &str = "installation-state.json";
/// Same constants as `LegalConsentService` so existing WPF consent stays valid.
pub const CURRENT_EULA_VERSION: &str = "draft-2026-07-13";
pub const CURRENT_PRIVACY_VERSION: &str = "draft-2026-07-13";
/// Same as `FirstRunService.CurrentWizardVersion`.
pub const CURRENT_WIZARD_VERSION: i32 = 1;

const EULA_TEXT: &str =
    include_str!("../../../../../src/CreatorControlSuite.App/Legal/EULA-DRAFT.txt");
const PRIVACY_TEXT: &str =
    include_str!("../../../../../src/CreatorControlSuite.App/Legal/PRIVACY-DRAFT.txt");

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LegalDocument {
    pub id: String,
    pub version: String,
    pub title: String,
    pub text: String,
    pub draft: bool,
}

pub fn legal_documents() -> Vec<LegalDocument> {
    vec![
        LegalDocument {
            id: "eula".into(),
            version: CURRENT_EULA_VERSION.into(),
            title: "Endbenutzer-Lizenzvereinbarung".into(),
            text: EULA_TEXT.into(),
            draft: true,
        },
        LegalDocument {
            id: "privacy".into(),
            version: CURRENT_PRIVACY_VERSION.into(),
            title: "Datenschutzhinweise".into(),
            text: PRIVACY_TEXT.into(),
            draft: true,
        },
    ]
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct LegalConsentState {
    #[serde(default)]
    pub eula_version: Option<String>,
    #[serde(default)]
    pub eula_accepted_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub privacy_version: Option<String>,
    #[serde(default)]
    pub privacy_acknowledged_at: Option<DateTime<Utc>>,
}

impl LegalConsentState {
    pub fn required(&self) -> bool {
        self.eula_accepted_at.is_none()
            || self.privacy_acknowledged_at.is_none()
            || self.eula_version.as_deref() != Some(CURRENT_EULA_VERSION)
            || self.privacy_version.as_deref() != Some(CURRENT_PRIVACY_VERSION)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct FirstRunState {
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub completed_version: i32,
    #[serde(default)]
    pub completed_at: Option<DateTime<Local>>,
}

impl FirstRunState {
    pub fn required(&self) -> bool {
        !self.completed || self.completed_version < CURRENT_WIZARD_VERSION
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct InstallationState {
    #[serde(default)]
    pub installed_version: String,
    #[serde(default)]
    pub installed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub last_started_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub previous_version: Option<String>,
    #[serde(default)]
    pub start_count: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InstallationTransition {
    pub is_first_install: bool,
    pub is_upgrade: bool,
    pub previous_version: Option<String>,
    pub current_version: String,
}

/// Wizard values; field names follow the C# FirstRunWindow inputs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FirstRunDraft {
    pub display_name: String,
    pub channel_name: String,
    pub obs_host: String,
    pub obs_port: i64,
    pub start_scene: String,
    pub live_scene: String,
    pub pause_scene: String,
    pub end_scene: String,
    pub overlay_root: String,
}

impl FirstRunDraft {
    pub fn from_settings(settings: &Value) -> Self {
        let text = |section: &str, key: &str| {
            settings[section][key]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        };
        Self {
            display_name: text("Branding", "DisplayName"),
            channel_name: Some(text("Branding", "ChannelName"))
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| text("Twitch", "ChannelName")),
            obs_host: text("Obs", "Host"),
            obs_port: settings["Obs"]["Port"].as_i64().unwrap_or(4455),
            start_scene: text("Obs", "StartScene"),
            live_scene: text("Obs", "LiveScene"),
            pause_scene: text("Obs", "PauseScene"),
            end_scene: text("Obs", "EndScene"),
            overlay_root: text("Overlay", "RootPath"),
        }
    }

    /// Validation of the C# wizard steps, in step order.
    pub fn validate(&self) -> Result<(), String> {
        if self.display_name.trim().is_empty() {
            return Err("Bitte einen Anzeigenamen eintragen.".into());
        }
        if !(1..=65535).contains(&self.obs_port) || self.obs_host.trim().is_empty() {
            return Err("Bitte einen gültigen OBS-Port eintragen.".into());
        }
        if [
            &self.start_scene,
            &self.live_scene,
            &self.pause_scene,
            &self.end_scene,
        ]
        .iter()
        .any(|scene| scene.trim().is_empty())
        {
            return Err("Bitte alle OBS-Szenennamen eintragen.".into());
        }
        Ok(())
    }

    /// Returns the edited settings value (other fields untouched).
    pub fn apply(&self, settings: &Value) -> Result<Value, String> {
        self.validate()?;
        let mut next = settings.clone();
        let set = |next: &mut Value, section: &str, key: &str, value: Value| {
            if !next[section].is_object() {
                next[section] = json!({});
            }
            next[section][key] = value;
        };
        let channel = self.channel_name.trim();
        set(
            &mut next,
            "Branding",
            "DisplayName",
            json!(self.display_name.trim()),
        );
        set(&mut next, "Branding", "ChannelName", json!(channel));
        set(&mut next, "Twitch", "ChannelName", json!(channel));
        set(&mut next, "Obs", "Host", json!(self.obs_host.trim()));
        set(&mut next, "Obs", "Port", json!(self.obs_port));
        set(
            &mut next,
            "Obs",
            "StartScene",
            json!(self.start_scene.trim()),
        );
        set(&mut next, "Obs", "LiveScene", json!(self.live_scene.trim()));
        set(
            &mut next,
            "Obs",
            "PauseScene",
            json!(self.pause_scene.trim()),
        );
        set(&mut next, "Obs", "EndScene", json!(self.end_scene.trim()));
        set(
            &mut next,
            "Overlay",
            "RootPath",
            json!(self.overlay_root.trim()),
        );
        Ok(next)
    }
}

#[derive(Debug, Clone)]
pub struct SetupStore {
    root: PathBuf,
}

impl SetupStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn read<T: for<'de> Deserialize<'de> + Default>(&self, file: &str) -> Result<T, String> {
        let path = self.root.join(file);
        match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|e| format!("{} ist beschädigt: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
            Err(e) => Err(format!(
                "{} konnte nicht gelesen werden: {e}",
                path.display()
            )),
        }
    }

    fn write<T: Serialize>(&self, file: &str, value: &T) -> Result<(), String> {
        write_atomic(&self.root.join(file), value)
    }

    pub fn legal_consent(&self) -> Result<LegalConsentState, String> {
        self.read(LEGAL_CONSENT_FILE)
    }

    pub fn accept_legal(&self, now: DateTime<Utc>) -> Result<LegalConsentState, String> {
        let state = LegalConsentState {
            eula_version: Some(CURRENT_EULA_VERSION.into()),
            eula_accepted_at: Some(now),
            privacy_version: Some(CURRENT_PRIVACY_VERSION.into()),
            privacy_acknowledged_at: Some(now),
        };
        self.write(LEGAL_CONSENT_FILE, &state)?;
        Ok(state)
    }

    pub fn first_run(&self) -> Result<FirstRunState, String> {
        self.read(FIRST_RUN_FILE)
    }

    pub fn complete_first_run(&self, now: DateTime<Local>) -> Result<FirstRunState, String> {
        let state = FirstRunState {
            completed: true,
            completed_version: CURRENT_WIZARD_VERSION,
            completed_at: Some(now),
        };
        self.write(FIRST_RUN_FILE, &state)?;
        Ok(state)
    }

    pub fn installation(&self) -> Result<InstallationState, String> {
        self.read(INSTALLATION_STATE_FILE)
    }

    /// `InstallationStateService.RegisterStartAsync`: detects first install and upgrades.
    pub fn register_start(
        &self,
        version: &str,
        now: DateTime<Utc>,
    ) -> Result<InstallationTransition, String> {
        let path = self.root.join(INSTALLATION_STATE_FILE);
        let existing = path.exists();
        let mut state = self.installation()?;
        let first = !existing || state.installed_version.is_empty();
        let upgrade = !first && state.installed_version != version;
        let previous = (!first).then(|| state.installed_version.clone());
        if first || upgrade {
            state.previous_version = previous.clone().filter(|_| upgrade);
            state.installed_version = version.into();
            state.installed_at = Some(now);
        }
        state.last_started_at = Some(now);
        state.start_count += 1;
        self.write(INSTALLATION_STATE_FILE, &state)?;
        Ok(InstallationTransition {
            is_first_install: first,
            is_upgrade: upgrade,
            previous_version: if upgrade { previous } else { None },
            current_version: version.into(),
        })
    }
}

pub fn write_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    std::fs::write(&tmp, json)
        .and_then(|_| std::fs::rename(&tmp, path))
        .map_err(|e| format!("{} konnte nicht gespeichert werden: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csharp_consent_file_is_accepted_and_version_change_requires_consent_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = SetupStore::new(dir.path());
        assert!(store.legal_consent().unwrap().required());
        std::fs::write(
            dir.path().join(LEGAL_CONSENT_FILE),
            r#"{"EulaVersion":"draft-2026-07-13","EulaAcceptedAt":"2026-08-01T10:00:00+00:00","PrivacyVersion":"draft-2026-07-13","PrivacyAcknowledgedAt":"2026-08-01T10:00:00Z"}"#,
        )
        .unwrap();
        assert!(!store.legal_consent().unwrap().required());
        std::fs::write(
            dir.path().join(LEGAL_CONSENT_FILE),
            r#"{"EulaVersion":"draft-2026-01-01","EulaAcceptedAt":"2026-08-01T10:00:00Z","PrivacyVersion":"draft-2026-07-13","PrivacyAcknowledgedAt":"2026-08-01T10:00:00Z"}"#,
        )
        .unwrap();
        assert!(store.legal_consent().unwrap().required());
        let now = Utc::now();
        store.accept_legal(now).unwrap();
        let raw: Value =
            serde_json::from_slice(&std::fs::read(dir.path().join(LEGAL_CONSENT_FILE)).unwrap())
                .unwrap();
        assert_eq!(raw["EulaVersion"], CURRENT_EULA_VERSION);
        assert_eq!(raw["PrivacyVersion"], CURRENT_PRIVACY_VERSION);
        assert!(raw["PrivacyAcknowledgedAt"].is_string());
        assert!(!store.legal_consent().unwrap().required());
        std::fs::write(dir.path().join(LEGAL_CONSENT_FILE), "{").unwrap();
        assert!(store.legal_consent().unwrap_err().contains("beschädigt"));
        let docs = legal_documents();
        assert_eq!(docs[0].title, "Endbenutzer-Lizenzvereinbarung");
        assert!(docs[1].text.contains("DATENSCHUTZ") || docs[1].text.contains("Datenschutz"));
    }

    #[test]
    fn first_run_state_matches_csharp_rules() {
        let dir = tempfile::tempdir().unwrap();
        let store = SetupStore::new(dir.path());
        assert!(store.first_run().unwrap().required());
        std::fs::write(
            dir.path().join(FIRST_RUN_FILE),
            r#"{"Completed":true,"CompletedVersion":0,"CompletedAt":"2026-08-01T12:00:00+02:00"}"#,
        )
        .unwrap();
        assert!(store.first_run().unwrap().required());
        store.complete_first_run(Local::now()).unwrap();
        assert!(!store.first_run().unwrap().required());
        let raw: Value =
            serde_json::from_slice(&std::fs::read(dir.path().join(FIRST_RUN_FILE)).unwrap())
                .unwrap();
        assert_eq!(raw["Completed"], true);
        assert_eq!(raw["CompletedVersion"], 1);
    }

    #[test]
    fn wizard_validates_in_step_order_and_writes_csharp_fields_only() {
        let settings = json!({
            "Branding":{"DisplayName":"Mein Stream","ChannelName":"","AccentColor":"#FF8C00"},
            "Twitch":{"ChannelName":"legacy","ClientId":"x"},
            "Obs":{"Host":"127.0.0.1","Port":4455,"StartScene":"Start","LiveScene":"Game","PauseScene":"Pause","EndScene":"Ende","AudioProfiles":[]},
            "Overlay":{"RootPath":""}
        });
        let mut draft = FirstRunDraft::from_settings(&settings);
        assert_eq!(draft.channel_name, "legacy");
        assert_eq!(draft.obs_port, 4455);
        draft.display_name = " ".into();
        draft.obs_port = 0;
        assert_eq!(
            draft.validate().unwrap_err(),
            "Bitte einen Anzeigenamen eintragen."
        );
        draft.display_name = "Couch".into();
        assert_eq!(
            draft.validate().unwrap_err(),
            "Bitte einen gültigen OBS-Port eintragen."
        );
        draft.obs_port = 4460;
        draft.pause_scene = "".into();
        assert_eq!(
            draft.validate().unwrap_err(),
            "Bitte alle OBS-Szenennamen eintragen."
        );
        draft.pause_scene = " BRB ".into();
        draft.channel_name = " couchchannel ".into();
        let next = draft.apply(&settings).unwrap();
        assert_eq!(next["Branding"]["DisplayName"], "Couch");
        assert_eq!(next["Branding"]["ChannelName"], "couchchannel");
        assert_eq!(next["Twitch"]["ChannelName"], "couchchannel");
        assert_eq!(next["Twitch"]["ClientId"], "x");
        assert_eq!(next["Obs"]["Port"], 4460);
        assert_eq!(next["Obs"]["PauseScene"], "BRB");
        assert_eq!(next["Branding"]["AccentColor"], "#FF8C00");
    }

    #[test]
    fn installation_state_detects_first_install_restart_and_upgrade() {
        let dir = tempfile::tempdir().unwrap();
        let store = SetupStore::new(dir.path());
        let first = store.register_start("8.0.0-beta.1", Utc::now()).unwrap();
        assert!(first.is_first_install && !first.is_upgrade);
        let again = store.register_start("8.0.0-beta.1", Utc::now()).unwrap();
        assert!(!again.is_first_install && !again.is_upgrade);
        let upgrade = store.register_start("8.0.0-beta.2", Utc::now()).unwrap();
        assert!(upgrade.is_upgrade);
        assert_eq!(upgrade.previous_version.as_deref(), Some("8.0.0-beta.1"));
        let state = store.installation().unwrap();
        assert_eq!(state.start_count, 3);
        assert_eq!(state.installed_version, "8.0.0-beta.2");
        assert_eq!(state.previous_version.as_deref(), Some("8.0.0-beta.1"));
        let raw: Value = serde_json::from_slice(
            &std::fs::read(dir.path().join(INSTALLATION_STATE_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(raw["StartCount"], 3);
        assert!(raw["LastStartedAt"].is_string());
    }
}
