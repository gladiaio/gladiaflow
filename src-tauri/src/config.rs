// File-based config manager for API key storage
use crate::audio::AudioDeviceSelection;
use crate::vocabulary::{default_custom_vocabulary, CustomVocabEntry};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

static CONFIG_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn config_mutex() -> &'static Mutex<()> {
    CONFIG_LOCK.get_or_init(|| Mutex::new(()))
}

/// Default endpointing (seconds) used when the field is absent.
pub const DEFAULT_ENDPOINTING: f64 = 0.1;

/// Default activation mode used when the field is absent.
pub const DEFAULT_ACTIVATION_MODE: &str = "push-to-talk";

/// Gladia Classic API base URL, used when no API base URL is configured:
/// installs set up before Gladia Connect keep it. Onboarding saves the
/// chosen Gladia Connect address explicitly.
pub const DEFAULT_API_BASE_URL: &str = "https://api.gladia.io";

fn default_hotkey() -> String {
    if cfg!(target_os = "macos") {
        "Fn".to_string()
    } else {
        "Ctrl".to_string()
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
#[serde(default)]
struct Config {
    #[serde(skip_serializing_if = "Option::is_none")]
    api_key: Option<String>,
    hotkey: Option<String>,
    languages: Option<Vec<String>>,
    code_switching: Option<bool>,
    /// Whether to leave the final transcription on the clipboard after a
    /// dictation session (instead of restoring the user's original clipboard).
    copy_to_clipboard: Option<bool>,
    /// Whether partial transcripts are typed into the focused app while the
    /// user speaks, then corrected when each final arrives (off by default).
    live_typing: Option<bool>,
    /// How the trigger key starts a dictation: "push-to-talk" (hold) or
    /// "toggle" (press once to start, once to stop).
    activation_mode: Option<String>,
    custom_vocabulary: Option<Vec<CustomVocabEntry>>,
    /// Endpointing duration (seconds of silence before an utterance is
    /// considered final). Missing (older config files) defaults to 0.1 —
    /// see `endpointing`.
    endpointing: Option<f64>,
    /// Input selection policy. Older versions did not persist this setting;
    /// those installs intentionally migrate to the latency-safe automatic mode.
    audio_device_selection: Option<AudioDeviceSelection>,
    /// One-time flag: whether we've cleared the stale macOS Accessibility (TCC)
    /// entry left by older ad-hoc-signed builds. See `is_tcc_reset_done`.
    accessibility_tcc_reset_done: Option<bool>,
    /// Whether the native Accessibility prompt has been shown at least once.
    accessibility_prompted: Option<bool>,
    /// One-time TCC cleanup generation; bumped when a new migration reset is required.
    accessibility_cleanup_generation: Option<u32>,
    /// The app version that last ran. Used to seed vocabulary on upgrade and for logging.
    #[serde(skip_serializing_if = "Option::is_none")]
    installed_version: Option<String>,
    /// Gladia API base URL (normalized, no trailing slash): the Gladia
    /// Connect address chosen at onboarding, or one set from the developer
    /// settings. Absent means `DEFAULT_API_BASE_URL`.
    #[serde(skip_serializing_if = "Option::is_none")]
    api_base_url: Option<String>,
    /// Live model chosen per API base URL (effective URL → model code name):
    /// each host offers its own models. No entry means the host's default.
    #[serde(skip_serializing_if = "Option::is_none")]
    live_models: Option<BTreeMap<String, String>>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            api_key: None,
            hotkey: Some(default_hotkey()),
            languages: Some(vec!["en".to_string()]),
            code_switching: Some(false),
            copy_to_clipboard: Some(false),
            live_typing: Some(false),
            activation_mode: Some(DEFAULT_ACTIVATION_MODE.to_string()),
            custom_vocabulary: Some(default_custom_vocabulary()),
            endpointing: Some(DEFAULT_ENDPOINTING),
            audio_device_selection: Some(AudioDeviceSelection::Automatic),
            accessibility_tcc_reset_done: Some(false),
            accessibility_prompted: Some(false),
            accessibility_cleanup_generation: Some(0),
            installed_version: None,
            api_base_url: None,
            live_models: None,
        }
    }
}

impl Config {
    /// Replace `None` with sensible defaults for fields that should never be null on disk.
    fn fill_defaults(&mut self) {
        let defaults = Config::default();
        if self.hotkey.is_none() {
            self.hotkey = defaults.hotkey;
        }
        if self.languages.is_none() {
            self.languages = defaults.languages;
        }
        if self.code_switching.is_none() {
            self.code_switching = defaults.code_switching;
        }
        if self.copy_to_clipboard.is_none() {
            self.copy_to_clipboard = defaults.copy_to_clipboard;
        }
        if self.live_typing.is_none() {
            self.live_typing = defaults.live_typing;
        }
        if self.activation_mode.is_none() {
            self.activation_mode = defaults.activation_mode;
        }
        if self.custom_vocabulary.is_none() {
            self.custom_vocabulary = defaults.custom_vocabulary;
        }
        if self.endpointing.is_none() {
            self.endpointing = defaults.endpointing;
        }
        if self.audio_device_selection.is_none() {
            self.audio_device_selection = defaults.audio_device_selection;
        }
        if self.accessibility_tcc_reset_done.is_none() {
            self.accessibility_tcc_reset_done = defaults.accessibility_tcc_reset_done;
        }
        if self.accessibility_prompted.is_none() {
            self.accessibility_prompted = defaults.accessibility_prompted;
        }
        if self.accessibility_cleanup_generation.is_none() {
            self.accessibility_cleanup_generation = defaults.accessibility_cleanup_generation;
        }
    }

    /// The Gladia API base URL requests should go to: the custom URL when
    /// one is set, production otherwise.
    fn effective_api_base_url(&self) -> String {
        match self.api_base_url.as_deref() {
            Some(url) if !url.is_empty() => url.to_string(),
            _ => DEFAULT_API_BASE_URL.to_string(),
        }
    }

    /// The live model chosen for the effective API base URL, if any.
    fn live_model(&self) -> Option<String> {
        self.live_models
            .as_ref()?
            .get(&self.effective_api_base_url())
            .cloned()
    }

    /// Choose `model` for the effective API base URL; `None` (or blank)
    /// goes back to the host's default.
    fn set_live_model(&mut self, model: Option<String>) {
        let url = self.effective_api_base_url();
        let models = self.live_models.get_or_insert_with(BTreeMap::new);
        match model.map(|model| model.trim().to_string()) {
            Some(model) if !model.is_empty() => {
                models.insert(url, model);
            }
            _ => {
                models.remove(&url);
            }
        }
        if models.is_empty() {
            self.live_models = None;
        }
    }
}

pub fn get_config_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| {
        let fallback = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned());
        PathBuf::from(fallback)
    });
    base.join("gladiaflow").join("config.json")
}

fn with_config(f: impl FnOnce(&mut Config)) -> Result<(), String> {
    let _guard = config_mutex().lock().unwrap();
    with_config_at(&get_config_path(), f)
}

fn with_config_at(path: &Path, f: impl FnOnce(&mut Config)) -> Result<(), String> {
    let mut config = load_config_from_path(path)?;
    f(&mut config);
    write_config_to_path(path, &config)
}

fn read_config<T>(f: impl FnOnce(&Config) -> T) -> Result<T, String> {
    let _guard = config_mutex().lock().unwrap();
    Ok(f(&load_config_inner()?))
}

fn load_config_inner() -> Result<Config, String> {
    load_config_from_path(&get_config_path())
}

fn load_config_from_path(path: &Path) -> Result<Config, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Config::default());
        }
        Err(error) => {
            let message = format!(
                "Failed to read existing config at {}: {error}",
                path.display()
            );
            log::error!("[config] {message}");
            return Err(message);
        }
    };

    let mut config: Config = serde_json::from_str(&text).map_err(|error| {
        let message = format!(
            "Failed to parse existing config at {}: {error}",
            path.display()
        );
        log::error!("[config] {message}");
        message
    })?;
    config.fill_defaults();
    Ok(config)
}

fn write_config_to_path(path: &Path, config: &Config) -> Result<(), String> {
    let mut config = config.clone();
    preserve_custom_vocabulary(path, &mut config);
    config.fill_defaults();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    let temp_path = path.with_extension("tmp");
    fs::write(&temp_path, json).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temp_path, std::fs::Permissions::from_mode(0o600)).ok();
    }
    fs::rename(&temp_path, path).map_err(|e| e.to_string())?;
    Ok(())
}

/// Keep vocabulary on disk when a partial config write omits it.
fn preserve_custom_vocabulary(path: &Path, config: &mut Config) {
    if config.custom_vocabulary.is_some() {
        return;
    }
    if !path.exists() {
        return;
    }
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    if let Some(vocab) = value.get("custom_vocabulary") {
        if let Ok(parsed) = serde_json::from_value::<Vec<CustomVocabEntry>>(vocab.clone()) {
            if !parsed.is_empty() {
                config.custom_vocabulary = Some(parsed);
            }
        }
    }
}

/// Endpointing in seconds. Defaults to `DEFAULT_ENDPOINTING` when absent.
/// Used internally (e.g. as the fallback in `init_gladia_session`); the
/// `get_endpointing` Tauri command wraps this for the frontend.
pub fn endpointing() -> Result<f64, String> {
    read_config(|config| config.endpointing.unwrap_or(DEFAULT_ENDPOINTING))
}

/// Whether the final transcription should be left on the clipboard after a
/// dictation session. Defaults to `false` when absent. The
/// `get_copy_to_clipboard` Tauri command wraps this for the frontend.
pub fn copy_to_clipboard() -> Result<bool, String> {
    read_config(|config| config.copy_to_clipboard.unwrap_or(false))
}

/// Whether partial transcripts are typed live. Defaults to `false` when
/// absent. The `get_live_typing` Tauri command wraps this for the frontend.
pub fn live_typing() -> Result<bool, String> {
    read_config(|config| config.live_typing.unwrap_or(false))
}

/// The trigger key when it stays held for the whole dictation
/// (push-to-talk), `None` in toggle mode.
pub fn held_hotkey() -> Result<Option<String>, String> {
    read_config(|config| {
        let mode = config
            .activation_mode
            .as_deref()
            .unwrap_or(DEFAULT_ACTIVATION_MODE);
        (mode == DEFAULT_ACTIVATION_MODE)
            .then(|| config.hotkey.clone().unwrap_or_else(default_hotkey))
    })
}

pub fn audio_device_selection() -> Result<AudioDeviceSelection, String> {
    read_config(|config| {
        config
            .audio_device_selection
            .clone()
            .unwrap_or(AudioDeviceSelection::Automatic)
    })
}

/// Effective Gladia API base URL (no trailing slash). See
/// `Config::effective_api_base_url`.
pub fn api_base_url() -> Result<String, String> {
    read_config(Config::effective_api_base_url)
}

/// The live model chosen for the current API base URL; `None` lets the host
/// pick its default.
pub fn live_model() -> Result<Option<String>, String> {
    read_config(Config::live_model)
}

/// The API base URL to check a key against: `requested` when given
/// (onboarding checks the address it is about to save), the effective one
/// otherwise.
pub fn api_base_url_or_configured(requested: Option<&str>) -> Result<String, String> {
    match normalize_api_base_url(requested.unwrap_or(""))? {
        Some(url) => Ok(url),
        None => api_base_url(),
    }
}

/// Validate and normalize a user-supplied API base URL. Blank input means
/// "use the default" and yields `None`. Plain `http` is accepted so a local
/// API can be targeted during development.
pub fn normalize_api_base_url(raw: &str) -> Result<Option<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let url = url::Url::parse(trimmed).map_err(|_| {
        format!("\"{trimmed}\" is not a valid URL (expected e.g. https://api.gladia.io).")
    })?;
    if url.scheme() != "https" && url.scheme() != "http" {
        return Err("The API URL must start with https:// or http://.".into());
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err("The API URL must include a host.".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("The API URL must not contain credentials.".into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("The API URL must not contain a query string or fragment.".into());
    }
    Ok(Some(url.as_str().trim_end_matches('/').to_string()))
}

pub fn save_custom_vocabulary(vocabulary: Vec<CustomVocabEntry>) -> Result<(), String> {
    with_config(|config| {
        config.custom_vocabulary = Some(vocabulary);
    })
}

pub fn get_custom_vocabulary() -> Result<Vec<CustomVocabEntry>, String> {
    read_config(|config| config.custom_vocabulary.clone().unwrap_or_default())
}

/// Seed the built-in default vocabulary when the list is missing or empty.
pub fn seed_default_vocabulary_if_empty() -> Result<bool, String> {
    let mut seeded = false;
    with_config(|config| {
        let empty = config
            .custom_vocabulary
            .as_ref()
            .is_none_or(|entries| entries.is_empty());
        if empty {
            config.custom_vocabulary = Some(default_custom_vocabulary());
            seeded = true;
        }
    })?;
    Ok(seeded)
}

/// Whether the one-time macOS Accessibility TCC reset has already run.
/// Missing field (older config files) is treated as "not done".
pub fn is_tcc_reset_done() -> Result<bool, String> {
    read_config(|config| config.accessibility_tcc_reset_done.unwrap_or(false))
}

pub fn mark_tcc_reset_done() -> Result<(), String> {
    with_config(|config| {
        config.accessibility_tcc_reset_done = Some(true);
    })
}

/// The app version recorded on the last run, or `None` for a fresh install.
pub fn get_installed_version() -> Result<Option<String>, String> {
    read_config(|config| config.installed_version.clone())
}

pub fn set_installed_version(version: &str) -> Result<(), String> {
    with_config(|config| {
        config.installed_version = Some(version.to_string());
    })
}

/// Whether the native Accessibility prompt has been shown.
pub fn is_accessibility_prompted() -> Result<bool, String> {
    read_config(|config| config.accessibility_prompted.unwrap_or(false))
}

pub fn mark_accessibility_prompted() -> Result<(), String> {
    with_config(|config| {
        config.accessibility_prompted = Some(true);
    })
}

pub fn get_cleanup_generation() -> Result<u32, String> {
    read_config(|config| config.accessibility_cleanup_generation.unwrap_or(0))
}

pub fn set_cleanup_generation(generation: u32) -> Result<(), String> {
    with_config(|config| {
        config.accessibility_cleanup_generation = Some(generation);
    })
}

// --- Tauri commands ---
// These own their persistence logic directly (no internal wrapper indirection),
// mirroring the command style in `vocabulary.rs`.

/// Save the API key and, when given, the API base URL it was checked
/// against, in one write. Without an address the configured one is kept.
#[tauri::command]
pub async fn save_api_key(api_key: String, api_base_url: Option<String>) -> Result<(), String> {
    let api_base_url = normalize_api_base_url(api_base_url.as_deref().unwrap_or(""))?;
    let _guard = config_mutex().lock().unwrap();
    let result = save_api_key_at(&get_config_path(), api_key, api_base_url);
    match &result {
        Ok(()) => log::info!("[config] API key save succeeded (present=true)"),
        Err(error) => log::error!("[config] API key save failed: {error}"),
    }
    result
}

fn save_api_key_at(
    path: &Path,
    api_key: String,
    api_base_url: Option<String>,
) -> Result<(), String> {
    with_config_at(path, |config| {
        config.api_key = Some(api_key);
        if api_base_url.is_some() {
            config.api_base_url = api_base_url;
        }
    })
}

#[tauri::command]
pub async fn get_api_key() -> Result<Option<String>, String> {
    let result = read_config(|config| config.api_key.clone());
    match &result {
        Ok(api_key) => log::info!(
            "[config] API key load succeeded (present={})",
            api_key.as_ref().is_some_and(|key| !key.is_empty())
        ),
        Err(error) => log::error!("[config] API key load failed: {error}"),
    }
    result
}

#[tauri::command]
pub async fn delete_api_key() -> Result<(), String> {
    let _guard = config_mutex().lock().unwrap();
    delete_api_key_at(&get_config_path())
}

fn delete_api_key_at(path: &Path) -> Result<(), String> {
    with_config_at(path, |config| {
        config.api_key = None;
    })
}

#[tauri::command]
pub async fn reset_corrupted_config(confirmed: bool) -> Result<String, String> {
    let _guard = config_mutex().lock().unwrap();
    let timestamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ").to_string();
    reset_corrupted_config_at(&get_config_path(), confirmed, &timestamp)
        .map(|path| path.to_string_lossy().into_owned())
}

fn reset_corrupted_config_at(
    path: &Path,
    confirmed: bool,
    timestamp: &str,
) -> Result<PathBuf, String> {
    if !confirmed {
        return Err("Settings reset requires explicit user confirmation.".into());
    }

    if load_config_from_path(path).is_ok() {
        return Err("Settings reset refused because the configuration is readable.".into());
    }

    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("config");
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("json");
    let backup_path = path.with_file_name(format!("{stem}.broken-{timestamp}.{extension}"));
    if backup_path.exists() {
        return Err(format!(
            "Settings backup already exists at {}.",
            backup_path.display()
        ));
    }

    fs::rename(path, &backup_path).map_err(|error| {
        format!(
            "Failed to back up unreadable settings from {} to {}: {error}",
            path.display(),
            backup_path.display()
        )
    })?;

    if let Err(write_error) = write_config_to_path(path, &Config::default()) {
        let temp_path = path.with_extension("tmp");
        if temp_path.is_file() {
            let _ = fs::remove_file(&temp_path);
        }
        if let Err(restore_error) = fs::rename(&backup_path, path) {
            let message = format!(
                "Failed to create fresh settings ({write_error}) and failed to restore the backup ({restore_error}). Backup remains at {}.",
                backup_path.display()
            );
            log::error!("[config] {message}");
            return Err(message);
        }

        let message = format!(
            "Failed to create fresh settings; the original file was restored: {write_error}"
        );
        log::error!("[config] {message}");
        return Err(message);
    }

    log::info!(
        "[config] user-confirmed settings reset succeeded; unreadable config backed up to {}",
        backup_path.display()
    );
    Ok(backup_path)
}

#[tauri::command]
pub async fn save_hotkey(hotkey: String) -> Result<(), String> {
    crate::hotkey::validate_hotkey(&hotkey)?;
    log::info!("[hotkey] saving shortcut config: {hotkey:?}");
    with_config(|config| {
        config.hotkey = Some(hotkey);
    })
}

#[tauri::command]
pub async fn get_hotkey() -> Result<Option<String>, String> {
    read_config(|config| config.hotkey.clone())
}

#[tauri::command]
pub async fn save_language_settings(
    languages: Vec<String>,
    code_switching: bool,
) -> Result<(), String> {
    with_config(|config| {
        config.languages = Some(languages);
        config.code_switching = Some(code_switching);
    })
}

#[tauri::command]
pub async fn get_language_settings() -> Result<(Option<Vec<String>>, Option<bool>), String> {
    read_config(|config| (config.languages.clone(), config.code_switching))
}

#[tauri::command]
pub async fn save_audio_device_selection(selection: AudioDeviceSelection) -> Result<(), String> {
    with_config(|config| {
        config.audio_device_selection = Some(selection);
    })
}

#[tauri::command]
pub async fn get_audio_device_selection() -> Result<AudioDeviceSelection, String> {
    audio_device_selection()
}

#[tauri::command]
pub async fn save_endpointing(endpointing: f64) -> Result<(), String> {
    with_config(|config| {
        config.endpointing = Some(endpointing.clamp(0.05, 1.0));
    })
}

#[tauri::command]
pub async fn get_endpointing() -> Result<f64, String> {
    endpointing()
}

#[tauri::command]
pub async fn save_copy_to_clipboard(enabled: bool) -> Result<(), String> {
    with_config(|config| {
        config.copy_to_clipboard = Some(enabled);
    })
}

#[tauri::command]
pub async fn get_copy_to_clipboard() -> Result<bool, String> {
    copy_to_clipboard()
}

#[tauri::command]
pub async fn save_live_typing(enabled: bool) -> Result<(), String> {
    with_config(|config| {
        config.live_typing = Some(enabled);
    })
}

#[tauri::command]
pub async fn get_live_typing() -> Result<bool, String> {
    live_typing()
}

#[tauri::command]
pub async fn save_activation_mode(mode: String) -> Result<(), String> {
    if mode != "toggle" && mode != DEFAULT_ACTIVATION_MODE {
        return Err(format!("Unknown activation mode: {mode}"));
    }
    with_config(|config| {
        config.activation_mode = Some(mode);
    })
}

#[tauri::command]
pub async fn get_activation_mode() -> Result<String, String> {
    read_config(|config| {
        config
            .activation_mode
            .clone()
            .unwrap_or_else(|| DEFAULT_ACTIVATION_MODE.to_string())
    })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiBaseUrlSettings {
    api_base_url: Option<String>,
    effective_api_base_url: String,
    default_api_base_url: &'static str,
}

impl ApiBaseUrlSettings {
    fn from_config(config: &Config) -> Self {
        Self {
            api_base_url: config.api_base_url.clone(),
            effective_api_base_url: config.effective_api_base_url(),
            default_api_base_url: DEFAULT_API_BASE_URL,
        }
    }
}

#[tauri::command]
pub async fn get_api_base_url_settings() -> Result<ApiBaseUrlSettings, String> {
    read_config(ApiBaseUrlSettings::from_config)
}

/// Save a custom API base URL; `None` or blank resets to the default.
#[tauri::command]
pub async fn save_api_base_url(api_base_url: Option<String>) -> Result<ApiBaseUrlSettings, String> {
    let api_base_url = normalize_api_base_url(api_base_url.as_deref().unwrap_or(""))?;
    let _guard = config_mutex().lock().unwrap();
    save_api_base_url_at(&get_config_path(), api_base_url)
}

fn save_api_base_url_at(
    path: &Path,
    api_base_url: Option<String>,
) -> Result<ApiBaseUrlSettings, String> {
    let mut saved = None;
    with_config_at(path, |config| {
        config.api_base_url = api_base_url;
        saved = Some(ApiBaseUrlSettings::from_config(config));
    })?;
    let saved = saved.expect("with_config_at runs the closure on success");
    log::info!(
        "[config] API base URL saved (effective={})",
        saved.effective_api_base_url
    );
    Ok(saved)
}

/// Save the live model for the current API base URL; `None` or blank goes
/// back to the host's default.
#[tauri::command]
pub async fn save_live_model(model: Option<String>) -> Result<(), String> {
    with_config(|config| {
        config.set_live_model(model);
        log::info!(
            "[config] live model saved (api_base_url={}, model={})",
            config.effective_api_base_url(),
            config.live_model().as_deref().unwrap_or("default")
        );
    })
}

#[tauri::command]
pub async fn get_live_model() -> Result<Option<String>, String> {
    live_model()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Tests run in parallel and the clock can return the same value to two
    /// of them: the counter keeps each test's directory its own.
    static NEXT_TEST_DIR: AtomicU64 = AtomicU64::new(0);

    struct TestConfigDir(PathBuf);

    impl TestConfigDir {
        fn new() -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "gladiaflow-config-test-{}-{unique}-{}",
                std::process::id(),
                NEXT_TEST_DIR.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn config_path(&self) -> PathBuf {
            self.0.join("config.json")
        }
    }

    impl Drop for TestConfigDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn default_config_serializes_without_nulls() {
        let json = serde_json::to_string_pretty(&Config::default()).unwrap();
        assert!(!json.contains("null"));
        assert!(!json.contains("api_key"));
        assert!(!json.contains("installed_version"));
    }

    #[test]
    fn explicit_nulls_are_filled_on_load() {
        let json = r#"{
            "api_key": null,
            "hotkey": null,
            "languages": null,
            "code_switching": null,
            "copy_to_clipboard": null,
            "live_typing": null,
            "custom_vocabulary": null,
            "endpointing": null,
            "accessibility_tcc_reset_done": null,
            "accessibility_prompted": null,
            "accessibility_cleanup_generation": null,
            "installed_version": null
        }"#;
        let mut config: Config = serde_json::from_str(json).unwrap();
        config.fill_defaults();
        assert_eq!(config.hotkey.as_deref(), Some(default_hotkey().as_str()));
        assert_eq!(config.languages, Some(vec!["en".to_string()]));
        assert_eq!(config.code_switching, Some(false));
        assert_eq!(config.copy_to_clipboard, Some(false));
        assert_eq!(config.live_typing, Some(false));
        assert_eq!(config.custom_vocabulary, Some(default_custom_vocabulary()));
        assert_eq!(config.endpointing, Some(DEFAULT_ENDPOINTING));
        assert_eq!(
            config.audio_device_selection,
            Some(AudioDeviceSelection::Automatic)
        );
        assert_eq!(config.accessibility_tcc_reset_done, Some(false));
        assert_eq!(config.accessibility_prompted, Some(false));
        assert_eq!(config.accessibility_cleanup_generation, Some(0));
        assert!(config.api_key.is_none());
        assert!(config.installed_version.is_none());
    }

    #[test]
    fn accessibility_prompted_defaults_to_false() {
        let config = Config::default();
        assert_eq!(config.accessibility_prompted, Some(false));
    }

    #[test]
    fn accessibility_cleanup_generation_defaults_to_zero() {
        let config = Config::default();
        assert_eq!(config.accessibility_cleanup_generation, Some(0));
    }

    #[test]
    fn missing_audio_selection_migrates_to_automatic() {
        let mut config: Config = serde_json::from_str("{}").unwrap();
        config.fill_defaults();
        assert_eq!(
            config.audio_device_selection,
            Some(AudioDeviceSelection::Automatic)
        );
    }

    #[test]
    fn config_with_api_key_serializes_without_nulls() {
        let mut config = Config {
            api_key: Some("test-key".to_string()),
            ..Config::default()
        };
        config.fill_defaults();
        let json = serde_json::to_string_pretty(&config).unwrap();
        assert!(!json.contains("null"));
        let loaded: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.api_key.as_deref(), Some("test-key"));
        assert_eq!(loaded.hotkey.as_deref(), Some(default_hotkey().as_str()));
    }

    #[test]
    fn seed_default_vocabulary_if_empty_skips_non_empty() {
        let existing = vec![CustomVocabEntry {
            value: "acme".to_string(),
            pronunciations: None,
            language: None,
            intensity: 0.5,
        }];
        let config = Config {
            custom_vocabulary: Some(existing.clone()),
            ..Config::default()
        };
        let empty = config
            .custom_vocabulary
            .as_ref()
            .is_none_or(|entries| entries.is_empty());
        assert!(!empty);
        assert_ne!(config.custom_vocabulary, Some(default_custom_vocabulary()));
        assert_eq!(config.custom_vocabulary, Some(existing));
    }

    #[test]
    fn missing_config_loads_defaults() {
        let dir = TestConfigDir::new();
        let config = load_config_from_path(&dir.config_path()).unwrap();

        assert!(config.api_key.is_none());
        assert_eq!(config.hotkey.as_deref(), Some(default_hotkey().as_str()));
    }

    #[test]
    fn malformed_config_returns_error_without_modifying_file() {
        let dir = TestConfigDir::new();
        let path = dir.config_path();
        let malformed = r#"{"api_key":"secret""#;
        fs::write(&path, malformed).unwrap();

        assert!(load_config_from_path(&path).is_err());
        assert!(with_config_at(&path, |config| {
            config.hotkey = Some("CmdRight".to_string());
        })
        .is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), malformed);
    }

    #[test]
    fn unreadable_config_path_returns_error() {
        let dir = TestConfigDir::new();

        assert!(load_config_from_path(&dir.0).is_err());
        assert!(dir.0.is_dir());
    }

    #[test]
    fn updating_another_setting_preserves_api_key() {
        let dir = TestConfigDir::new();
        let path = dir.config_path();
        let config = Config {
            api_key: Some("secret".to_string()),
            hotkey: Some("Fn".to_string()),
            ..Config::default()
        };
        write_config_to_path(&path, &config).unwrap();

        with_config_at(&path, |config| {
            config.hotkey = Some("CmdRight".to_string());
        })
        .unwrap();

        let loaded = load_config_from_path(&path).unwrap();
        assert_eq!(loaded.api_key.as_deref(), Some("secret"));
        assert_eq!(loaded.hotkey.as_deref(), Some("CmdRight"));
    }

    #[test]
    fn deleting_api_key_preserves_other_settings() {
        let dir = TestConfigDir::new();
        let path = dir.config_path();
        let config = Config {
            api_key: Some("secret".to_string()),
            hotkey: Some("CmdRight".to_string()),
            installed_version: Some("1.0.0".to_string()),
            ..Config::default()
        };
        write_config_to_path(&path, &config).unwrap();

        delete_api_key_at(&path).unwrap();

        let loaded = load_config_from_path(&path).unwrap();
        assert!(loaded.api_key.is_none());
        assert_eq!(loaded.hotkey.as_deref(), Some("CmdRight"));
        assert_eq!(loaded.installed_version.as_deref(), Some("1.0.0"));
    }

    #[test]
    fn corrupted_config_reset_requires_explicit_confirmation() {
        let dir = TestConfigDir::new();
        let path = dir.config_path();
        let malformed = r#"{"api_key":"secret""#;
        fs::write(&path, malformed).unwrap();

        let result = reset_corrupted_config_at(&path, false, "20260831T120000000Z");

        assert!(result.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), malformed);
    }

    #[test]
    fn corrupted_config_reset_refuses_a_readable_config() {
        let dir = TestConfigDir::new();
        let path = dir.config_path();
        let config = Config {
            api_key: Some("secret".to_string()),
            ..Config::default()
        };
        write_config_to_path(&path, &config).unwrap();

        let result = reset_corrupted_config_at(&path, true, "20260831T120000000Z");

        assert!(result.is_err());
        assert_eq!(
            load_config_from_path(&path).unwrap().api_key.as_deref(),
            Some("secret")
        );
    }

    #[test]
    fn corrupted_config_reset_backs_up_the_original_and_writes_defaults() {
        let dir = TestConfigDir::new();
        let path = dir.config_path();
        let malformed = r#"{"api_key":"secret""#;
        fs::write(&path, malformed).unwrap();

        let backup = reset_corrupted_config_at(&path, true, "20260831T120000000Z").unwrap();

        assert_eq!(fs::read_to_string(&backup).unwrap(), malformed);
        let reset = load_config_from_path(&path).unwrap();
        assert!(reset.api_key.is_none());
        assert_eq!(reset.hotkey.as_deref(), Some(default_hotkey().as_str()));
    }

    #[test]
    fn corrupted_config_reset_restores_the_original_when_default_write_fails() {
        let dir = TestConfigDir::new();
        let path = dir.config_path();
        let malformed = r#"{"api_key":"secret""#;
        fs::write(&path, malformed).unwrap();
        fs::create_dir(path.with_extension("tmp")).unwrap();

        let result = reset_corrupted_config_at(&path, true, "20260831T120000000Z");

        assert!(result.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), malformed);
        assert!(!dir
            .0
            .join("config.broken-20260831T120000000Z.json")
            .exists());
    }

    #[test]
    fn api_base_url_defaults_to_production() {
        let config = Config::default();
        assert_eq!(config.effective_api_base_url(), DEFAULT_API_BASE_URL);
        let json = serde_json::to_string(&config).unwrap();
        assert!(!json.contains("api_base_url"));
    }

    #[test]
    fn custom_api_base_url_overrides_default() {
        let mut config = Config {
            api_base_url: Some("http://localhost:8080".to_string()),
            ..Config::default()
        };
        assert_eq!(config.effective_api_base_url(), "http://localhost:8080");

        config.api_base_url = Some(String::new());
        assert_eq!(config.effective_api_base_url(), DEFAULT_API_BASE_URL);

        config.api_base_url = None;
        assert_eq!(config.effective_api_base_url(), DEFAULT_API_BASE_URL);
    }

    #[test]
    fn normalize_api_base_url_accepts_and_trims_valid_urls() {
        for (raw, expected) in [
            ("https://api.gladia.io", "https://api.gladia.io"),
            ("  https://api.gladia.io/  ", "https://api.gladia.io"),
            ("http://localhost:8080", "http://localhost:8080"),
            ("http://127.0.0.1:3000/", "http://127.0.0.1:3000"),
            (
                "https://staging.example.com/proxy/",
                "https://staging.example.com/proxy",
            ),
        ] {
            assert_eq!(
                normalize_api_base_url(raw).unwrap().as_deref(),
                Some(expected),
                "{raw}"
            );
        }
    }

    #[test]
    fn normalize_api_base_url_treats_blank_as_default() {
        assert_eq!(normalize_api_base_url("").unwrap(), None);
        assert_eq!(normalize_api_base_url("   ").unwrap(), None);
    }

    #[test]
    fn normalize_api_base_url_rejects_invalid_urls() {
        for raw in [
            "api.gladia.io",
            "not a url",
            "ftp://api.gladia.io",
            "file:///tmp/api",
            "https://user:pass@api.gladia.io",
            "https://api.gladia.io/?region=eu-west",
            "https://api.gladia.io/#frag",
        ] {
            assert!(normalize_api_base_url(raw).is_err(), "should reject {raw}");
        }
    }

    #[test]
    fn live_model_is_chosen_per_api_base_url() {
        let mut config = Config::default();
        assert_eq!(config.live_model(), None);

        config.set_live_model(Some("solaria-1".to_string()));
        config.api_base_url = Some("https://eu1.api.gladia.io".to_string());
        assert_eq!(config.live_model(), None);
        config.set_live_model(Some(" solaria-3 ".to_string()));
        assert_eq!(config.live_model().as_deref(), Some("solaria-3"));

        config.api_base_url = None;
        assert_eq!(config.live_model().as_deref(), Some("solaria-1"));

        config.set_live_model(None);
        assert_eq!(config.live_model(), None);
        config.api_base_url = Some("https://eu1.api.gladia.io".to_string());
        config.set_live_model(Some(String::new()));
        assert_eq!(config.live_model(), None);
        assert!(config.live_models.is_none());
        let json = serde_json::to_string(&config).unwrap();
        assert!(!json.contains("live_models"));
    }

    #[test]
    fn saving_api_base_url_preserves_other_settings() {
        let dir = TestConfigDir::new();
        let path = dir.config_path();
        let config = Config {
            api_key: Some("secret".to_string()),
            hotkey: Some("CmdRight".to_string()),
            ..Config::default()
        };
        write_config_to_path(&path, &config).unwrap();

        let saved = save_api_base_url_at(&path, Some("http://localhost:8080".to_string())).unwrap();
        assert_eq!(saved.effective_api_base_url, "http://localhost:8080");

        let loaded = load_config_from_path(&path).unwrap();
        assert_eq!(loaded.api_key.as_deref(), Some("secret"));
        assert_eq!(loaded.hotkey.as_deref(), Some("CmdRight"));
        assert_eq!(loaded.effective_api_base_url(), "http://localhost:8080");

        let saved = save_api_base_url_at(&path, None).unwrap();
        assert_eq!(saved.api_base_url, None);
        assert_eq!(saved.effective_api_base_url, DEFAULT_API_BASE_URL);
    }

    #[test]
    fn existing_config_without_api_base_url_keeps_gladia_classic() {
        let dir = TestConfigDir::new();
        let path = dir.config_path();
        fs::write(&path, r#"{"api_key":"classic-key","hotkey":"Fn"}"#).unwrap();

        let loaded = load_config_from_path(&path).unwrap();
        assert_eq!(loaded.api_base_url, None);
        assert_eq!(loaded.effective_api_base_url(), "https://api.gladia.io");

        with_config_at(&path, |config| {
            config.hotkey = Some("CmdRight".to_string());
        })
        .unwrap();
        let on_disk = fs::read_to_string(&path).unwrap();
        assert!(!on_disk.contains("api_base_url"), "{on_disk}");
    }

    #[test]
    fn onboarding_saves_the_key_with_the_chosen_connect_address() {
        for address in ["https://eu.api.gladia.io", "https://us.api.gladia.io"] {
            let dir = TestConfigDir::new();
            let path = dir.config_path();

            let api_base_url = normalize_api_base_url(address).unwrap();
            save_api_key_at(&path, "workspace_live_sk_key".to_string(), api_base_url).unwrap();

            let loaded = load_config_from_path(&path).unwrap();
            assert_eq!(loaded.api_key.as_deref(), Some("workspace_live_sk_key"));
            assert_eq!(loaded.api_base_url.as_deref(), Some(address));
            assert_eq!(loaded.effective_api_base_url(), address);
        }
    }

    #[test]
    fn saving_a_key_without_an_address_keeps_the_configured_one() {
        let dir = TestConfigDir::new();
        let path = dir.config_path();
        save_api_key_at(&path, "classic-key".to_string(), None).unwrap();
        let loaded = load_config_from_path(&path).unwrap();
        assert_eq!(loaded.api_base_url, None);
        assert_eq!(loaded.effective_api_base_url(), DEFAULT_API_BASE_URL);

        save_api_base_url_at(&path, Some("http://localhost:8080".to_string())).unwrap();
        save_api_key_at(&path, "new-key".to_string(), None).unwrap();
        let loaded = load_config_from_path(&path).unwrap();
        assert_eq!(loaded.api_key.as_deref(), Some("new-key"));
        assert_eq!(
            loaded.api_base_url.as_deref(),
            Some("http://localhost:8080")
        );
    }

    #[test]
    fn requested_api_base_url_is_normalized_for_the_key_check() {
        assert_eq!(
            api_base_url_or_configured(Some("https://us.api.gladia.io/")).unwrap(),
            "https://us.api.gladia.io"
        );
        assert!(api_base_url_or_configured(Some("us.api.gladia.io")).is_err());
    }
}
