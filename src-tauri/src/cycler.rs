use std::collections::HashSet;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::transformer::{apply_transform, TransformId};

/// Maximum inactivity window for continuing an active cycle session (15 seconds per spec 3.3).
pub const SESSION_TIMEOUT: Duration = Duration::from_secs(15);

/// Platform-appropriate default global shortcut (Section 4.1).
pub fn default_shortcut() -> String {
    #[cfg(target_os = "macos")]
    {
        "Super+Alt+Shift+T".to_string()
    }
    #[cfg(not(target_os = "macos"))]
    {
        "Ctrl+Alt+Shift+T".to_string()
    }
}

/// Single item in the user's ordered transformation pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransformItemConfig {
    pub id: TransformId,
    pub enabled: bool,
}

/// Persistent application configuration stored in `settings.json` via `tauri-plugin-store`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    pub enabled: bool,
    pub shortcut: String,
    pub transforms: Vec<TransformItemConfig>,
    pub normalize_special_chars: bool,
    pub autostart: bool,
    pub restore_clipboard: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        let transforms = TransformId::all_default_order()
            .into_iter()
            .map(|id| TransformItemConfig {
                id,
                enabled: id.default_enabled(),
            })
            .collect();

        Self {
            enabled: true,
            shortcut: default_shortcut(),
            transforms,
            normalize_special_chars: true,
            autostart: false,
            restore_clipboard: true,
        }
    }
}

impl AppConfig {
    /// Ensures every built-in transformation exists exactly once (preserving saved order)
    /// and guarantees the shortcut string is non-empty.
    pub fn sanitize(mut self) -> Self {
        let mut seen = HashSet::new();
        let mut sanitized = Vec::new();
        for item in self.transforms {
            if seen.insert(item.id) {
                sanitized.push(item);
            }
        }
        for id in TransformId::all_default_order() {
            if seen.insert(id) {
                sanitized.push(TransformItemConfig {
                    id,
                    enabled: id.default_enabled(),
                });
            }
        }
        self.transforms = sanitized;

        if self.shortcut.trim().is_empty() {
            self.shortcut = default_shortcut();
        }
        self
    }

    /// Returns the ordered list of currently enabled transformation IDs.
    pub fn enabled_transforms(&self) -> Vec<TransformId> {
        self.transforms
            .iter()
            .filter(|item| item.enabled)
            .map(|item| item.id)
            .collect()
    }
}

/// Active reversible cycle session kept in memory (Section 3.3).
#[derive(Debug, Clone)]
pub struct CycleSession {
    pub original_text: String,
    pub last_emitted_text: String,
    pub current_step: usize, // 0 = original_text, 1..=N = active transforms
    pub updated_at: Instant,
}

/// Pure, testable state machine implementing the N+1 reversible cycle invariant.
#[derive(Debug, Default)]
pub struct CycleEngine {
    session: Option<CycleSession>,
}

/// Result of advancing the cycle engine with newly captured text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleAdvanceResult {
    pub output_text: String,
    pub step: usize,
    pub total_steps: usize,
    pub resumed_session: bool,
}

impl CycleEngine {
    pub fn new() -> Self {
        Self { session: None }
    }

    /// Clears any in-memory session (e.g., when transform order/selection changes).
    pub fn reset(&mut self) {
        self.session = None;
    }

    /// Advances the cycle using `captured` text at instant `now`.
    ///
    /// Returns `None` if no transformations are enabled (Section 3.3 empty-list guard).
    pub fn advance_at(
        &mut self,
        captured: &str,
        enabled_transforms: &[TransformId],
        normalize_special_chars: bool,
        now: Instant,
    ) -> Option<CycleAdvanceResult> {
        let n = enabled_transforms.len();
        if n == 0 {
            return None;
        }
        let cycle_len = n + 1;

        let is_continuing = self.session.as_ref().is_some_and(|session| {
            session.last_emitted_text == captured
                && now.saturating_duration_since(session.updated_at) < SESSION_TIMEOUT
        });

        let (original_text, next_step, resumed_session) = if is_continuing {
            let prev = self.session.as_ref().expect("checked is_some_and");
            let step = (prev.current_step + 1) % cycle_len;
            (prev.original_text.clone(), step, true)
        } else {
            (captured.to_string(), 1, false)
        };

        let output_text = if next_step == 0 {
            // Step 0 restores original_text verbatim (spaces, casing, punctuation, accents).
            original_text.clone()
        } else {
            let transform_id = enabled_transforms[next_step - 1];
            apply_transform(&original_text, transform_id, normalize_special_chars)
        };

        self.session = Some(CycleSession {
            original_text,
            last_emitted_text: output_text.clone(),
            current_step: next_step,
            updated_at: now,
        });

        Some(CycleAdvanceResult {
            output_text,
            step: next_step,
            total_steps: cycle_len,
            resumed_session,
        })
    }

    /// Advances the cycle at the current wall instant.
    pub fn advance(
        &mut self,
        captured: &str,
        enabled_transforms: &[TransformId],
        normalize_special_chars: bool,
    ) -> Option<CycleAdvanceResult> {
        self.advance_at(captured, enabled_transforms, normalize_special_chars, Instant::now())
    }
}

/// Manages clipboard backup across rapid consecutive presses so an earlier delayed
/// restore task never overwrites the clipboard during a subsequent press.
#[derive(Debug, Default)]
pub struct ClipboardBackupState {
    pub saved_text: Option<String>,
    pub generation: u64,
}

/// Application-wide managed state shared across commands, global shortcut handler, and tray.
pub struct AppState {
    /// Serializes hotpath executions (debouncing/concurrency lock per Section 3.4).
    pub execution_lock: Mutex<()>,
    /// Current persisted configuration.
    pub config: std::sync::Mutex<AppConfig>,
    /// In-memory cycle session state machine.
    pub engine: std::sync::Mutex<CycleEngine>,
    /// Currently registered shortcut string (if any).
    pub active_shortcut: std::sync::Mutex<Option<String>>,
    /// Temporarily suspended while the UI ShortcutRecorder is capturing keys.
    pub shortcut_suspended: std::sync::Mutex<bool>,
    /// Preserved user clipboard content and restore generation counter.
    pub clipboard_backup: std::sync::Mutex<ClipboardBackupState>,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        Self {
            execution_lock: Mutex::new(()),
            config: std::sync::Mutex::new(config),
            engine: std::sync::Mutex::new(CycleEngine::new()),
            active_shortcut: std::sync::Mutex::new(None),
            shortcut_suspended: std::sync::Mutex::new(false),
            clipboard_backup: std::sync::Mutex::new(ClipboardBackupState::default()),
        }
    }

    pub fn get_config(&self) -> AppConfig {
        self.config.lock().unwrap().clone()
    }

    pub fn set_config(&self, config: AppConfig) {
        *self.config.lock().unwrap() = config;
    }

    pub fn reset_cycle(&self) {
        self.engine.lock().unwrap().reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_reversible_cycle_matches_spec_example() {
        let mut engine = CycleEngine::new();
        let active = vec![
            TransformId::NoSpaces,
            TransformId::CamelCase,
            TransformId::TitleCase,
        ];
        let t0 = Instant::now();

        // Press 1: "hola mundo cruel" -> "holamundocruel"
        let r1 = engine.advance_at("hola mundo cruel", &active, true, t0).unwrap();
        assert_eq!(r1.output_text, "holamundocruel");
        assert_eq!(r1.step, 1);
        assert!(!r1.resumed_session);

        // Press 2: "holamundocruel" -> "holaMundoCruel"
        let r2 = engine
            .advance_at(&r1.output_text, &active, true, t0 + Duration::from_secs(1))
            .unwrap();
        assert_eq!(r2.output_text, "holaMundoCruel");
        assert_eq!(r2.step, 2);
        assert!(r2.resumed_session);

        // Press 3: "holaMundoCruel" -> "Hola Mundo Cruel"
        let r3 = engine
            .advance_at(&r2.output_text, &active, true, t0 + Duration::from_secs(2))
            .unwrap();
        assert_eq!(r3.output_text, "Hola Mundo Cruel");
        assert_eq!(r3.step, 3);
        assert!(r3.resumed_session);

        // Press 4: "Hola Mundo Cruel" -> "hola mundo cruel" (original restored verbatim)
        let r4 = engine
            .advance_at(&r3.output_text, &active, true, t0 + Duration::from_secs(3))
            .unwrap();
        assert_eq!(r4.output_text, "hola mundo cruel");
        assert_eq!(r4.step, 0);
        assert!(r4.resumed_session);

        // Press 5: wraps back to transform 1 ("holamundocruel")
        let r5 = engine
            .advance_at(&r4.output_text, &active, true, t0 + Duration::from_secs(4))
            .unwrap();
        assert_eq!(r5.output_text, "holamundocruel");
        assert_eq!(r5.step, 1);
        assert!(r5.resumed_session);
    }

    #[test]
    fn original_text_with_accents_and_punctuation_is_restored_verbatim() {
        let mut engine = CycleEngine::new();
        let active = vec![TransformId::CamelCase, TransformId::SnakeCase];
        let t0 = Instant::now();
        let original = "  ¡Canción RÁPIDA!  ";

        let r1 = engine.advance_at(original, &active, true, t0).unwrap();
        assert_eq!(r1.output_text, "cancionRapida");

        let r2 = engine
            .advance_at(&r1.output_text, &active, true, t0 + Duration::from_secs(1))
            .unwrap();
        assert_eq!(r2.output_text, "cancion_rapida");

        let r3 = engine
            .advance_at(&r2.output_text, &active, true, t0 + Duration::from_secs(2))
            .unwrap();
        assert_eq!(r3.output_text, original);
        assert_eq!(r3.step, 0);
    }

    #[test]
    fn edge_case_already_concatenated_text_cycles_and_returns_unchanged() {
        let mut engine = CycleEngine::new();
        let active = vec![
            TransformId::NoSpaces,
            TransformId::CamelCase,
            TransformId::TitleCase,
        ];
        let t0 = Instant::now();

        let r1 = engine.advance_at("holamundocruel", &active, true, t0).unwrap();
        assert_eq!(r1.output_text, "holamundocruel");
        assert_eq!(r1.step, 1);

        let r2 = engine
            .advance_at(&r1.output_text, &active, true, t0 + Duration::from_secs(1))
            .unwrap();
        assert_eq!(r2.output_text, "holamundocruel");
        assert_eq!(r2.step, 2);

        let r3 = engine
            .advance_at(&r2.output_text, &active, true, t0 + Duration::from_secs(2))
            .unwrap();
        assert_eq!(r3.output_text, "Holamundocruel");
        assert_eq!(r3.step, 3);

        let r4 = engine
            .advance_at(&r3.output_text, &active, true, t0 + Duration::from_secs(3))
            .unwrap();
        assert_eq!(r4.output_text, "holamundocruel");
        assert_eq!(r4.step, 0);
    }

    #[test]
    fn session_expires_after_15_seconds() {
        let mut engine = CycleEngine::new();
        let active = vec![TransformId::NoSpaces, TransformId::CamelCase];
        let t0 = Instant::now();

        let r1 = engine.advance_at("hola mundo", &active, true, t0).unwrap();
        assert_eq!(r1.output_text, "holamundo");
        assert_eq!(r1.step, 1);

        // After 15s, session expires and treats captured text as a new original_text.
        let r2 = engine
            .advance_at(&r1.output_text, &active, true, t0 + Duration::from_secs(15))
            .unwrap();
        assert!(!r2.resumed_session);
        assert_eq!(r2.step, 1);
        assert_eq!(r2.output_text, "holamundo");
    }

    #[test]
    fn different_captured_text_starts_new_session() {
        let mut engine = CycleEngine::new();
        let active = vec![TransformId::NoSpaces, TransformId::CamelCase];
        let t0 = Instant::now();

        let r1 = engine.advance_at("hola mundo", &active, true, t0).unwrap();
        assert_eq!(r1.output_text, "holamundo");

        let r2 = engine
            .advance_at("otro texto", &active, true, t0 + Duration::from_secs(1))
            .unwrap();
        assert!(!r2.resumed_session);
        assert_eq!(r2.step, 1);
        assert_eq!(r2.output_text, "otrotexto");
    }

    #[test]
    fn empty_transform_list_returns_none() {
        let mut engine = CycleEngine::new();
        assert!(engine.advance_at("hola mundo", &[], true, Instant::now()).is_none());
    }

    #[test]
    fn config_sanitize_adds_missing_and_deduplicates_transforms() {
        let raw = AppConfig {
            transforms: vec![
                TransformItemConfig {
                    id: TransformId::SnakeCase,
                    enabled: true,
                },
                TransformItemConfig {
                    id: TransformId::SnakeCase,
                    enabled: false,
                },
            ],
            shortcut: "  ".to_string(),
            ..AppConfig::default()
        };
        let clean = raw.sanitize();
        assert_eq!(clean.transforms.len(), 7);
        assert_eq!(clean.transforms[0].id, TransformId::SnakeCase);
        assert!(clean.transforms[0].enabled);
        assert_eq!(clean.shortcut, default_shortcut());
    }
}
