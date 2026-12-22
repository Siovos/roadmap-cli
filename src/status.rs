//! Statuts de phase et de tâche — source de vérité unique.
//!
//! Avant ce module, les quatre statuts étaient réécrits en dur dans une
//! trentaine de fichiers, et la liste `statuses` de `config.yml` — écrite par
//! `init` — n'était relue par personne. Toute addition (`closed` pour une
//! phase, `cancelled` pour une tâche) laissait donc derrière elle des endroits
//! qui l'ignoraient silencieusement.
//!
//! Les libellés et icônes viennent de `config.yml` s'ils y sont, sinon des
//! valeurs par défaut définies ici.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::OnceLock;

// ============================================================================
// Statut de phase
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PhaseStatus {
    #[default]
    Pending,
    InProgress,
    Done,
    Blocked,
    /// Rangée sans avoir été livrée : abandonnée, vidée par des déplacements,
    /// ou rendue à une autre équipe. À ne pas confondre avec `Done`.
    Closed,
}

impl PhaseStatus {
    pub const ALL: &'static [PhaseStatus] = &[
        PhaseStatus::Pending,
        PhaseStatus::InProgress,
        PhaseStatus::Done,
        PhaseStatus::Blocked,
        PhaseStatus::Closed,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            PhaseStatus::Pending => "pending",
            PhaseStatus::InProgress => "in_progress",
            PhaseStatus::Done => "done",
            PhaseStatus::Blocked => "blocked",
            PhaseStatus::Closed => "closed",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        PhaseStatus::ALL.iter().copied().find(|v| v.as_str() == s)
    }

    /// Libellé par défaut, surchargeable depuis `config.yml`.
    pub fn default_label(self) -> &'static str {
        match self {
            PhaseStatus::Pending => "À faire",
            PhaseStatus::InProgress => "En cours",
            PhaseStatus::Done => "Terminé",
            PhaseStatus::Blocked => "Bloqué",
            PhaseStatus::Closed => "Fermée",
        }
    }

    /// Icône par défaut, surchargeable depuis `config.yml`.
    pub fn default_icon(self) -> &'static str {
        match self {
            PhaseStatus::Pending => "⬜",
            PhaseStatus::InProgress => "🔄",
            PhaseStatus::Done => "✅",
            PhaseStatus::Blocked => "🚫",
            PhaseStatus::Closed => "⊘",
        }
    }

    pub fn label(self) -> String {
        display_overrides()
            .label(self.as_str())
            .unwrap_or_else(|| self.default_label().to_string())
    }

    pub fn icon(self) -> String {
        display_overrides()
            .icon(self.as_str())
            .unwrap_or_else(|| self.default_icon().to_string())
    }

    /// Classe CSS utilisée par les templates web (`status-in-progress`).
    pub fn css_class(self) -> &'static str {
        match self {
            PhaseStatus::Pending => "pending",
            PhaseStatus::InProgress => "in-progress",
            PhaseStatus::Done => "done",
            PhaseStatus::Blocked => "blocked",
            PhaseStatus::Closed => "closed",
        }
    }

    pub fn is_done(self) -> bool {
        self == PhaseStatus::Done
    }

    pub fn is_closed(self) -> bool {
        self == PhaseStatus::Closed
    }

    /// Plus rien n'est attendu de cette phase : ni `next`, ni `report` ne
    /// doivent en tirer des tâches.
    pub fn is_terminal(self) -> bool {
        matches!(self, PhaseStatus::Done | PhaseStatus::Closed)
    }

    /// La phase peut encore fournir du travail.
    pub fn is_open(self) -> bool {
        matches!(self, PhaseStatus::Pending | PhaseStatus::InProgress)
    }

    pub fn valid_values() -> String {
        PhaseStatus::ALL
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl fmt::Display for PhaseStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

// ============================================================================
// Statut de tâche
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    #[default]
    Pending,
    InProgress,
    Done,
    Blocked,
    /// Abandonnée : ne sera pas faite, et ne doit pas compter comme livrée.
    Cancelled,
}

impl TaskStatus {
    pub const ALL: &'static [TaskStatus] = &[
        TaskStatus::Pending,
        TaskStatus::InProgress,
        TaskStatus::Done,
        TaskStatus::Blocked,
        TaskStatus::Cancelled,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            TaskStatus::Pending => "pending",
            TaskStatus::InProgress => "in_progress",
            TaskStatus::Done => "done",
            TaskStatus::Blocked => "blocked",
            TaskStatus::Cancelled => "cancelled",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        TaskStatus::ALL.iter().copied().find(|v| v.as_str() == s)
    }

    pub fn default_label(self) -> &'static str {
        match self {
            TaskStatus::Pending => "À faire",
            TaskStatus::InProgress => "En cours",
            TaskStatus::Done => "Terminé",
            TaskStatus::Blocked => "Bloqué",
            TaskStatus::Cancelled => "Abandonnée",
        }
    }

    pub fn default_icon(self) -> &'static str {
        match self {
            TaskStatus::Pending => "⬜",
            TaskStatus::InProgress => "🔄",
            TaskStatus::Done => "✅",
            TaskStatus::Blocked => "🚫",
            TaskStatus::Cancelled => "⊘",
        }
    }

    pub fn label(self) -> String {
        display_overrides()
            .label(self.as_str())
            .unwrap_or_else(|| self.default_label().to_string())
    }

    pub fn icon(self) -> String {
        display_overrides()
            .icon(self.as_str())
            .unwrap_or_else(|| self.default_icon().to_string())
    }

    pub fn css_class(self) -> &'static str {
        match self {
            TaskStatus::Pending => "pending",
            TaskStatus::InProgress => "in-progress",
            TaskStatus::Done => "done",
            TaskStatus::Blocked => "blocked",
            TaskStatus::Cancelled => "cancelled",
        }
    }

    pub fn is_done(self) -> bool {
        self == TaskStatus::Done
    }

    pub fn is_cancelled(self) -> bool {
        self == TaskStatus::Cancelled
    }

    /// La tâche ne sera plus travaillée : elle sort des compteurs de reste à
    /// faire, de `next` et des « prochaines tâches » de `report`.
    pub fn is_terminal(self) -> bool {
        matches!(self, TaskStatus::Done | TaskStatus::Cancelled)
    }

    /// La tâche reste à faire, à un titre ou à un autre.
    pub fn is_open(self) -> bool {
        !self.is_terminal()
    }

    pub fn valid_values() -> String {
        TaskStatus::ALL
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl fmt::Display for TaskStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

// ============================================================================
// Libellés et icônes venus de config.yml
// ============================================================================

/// Surcharges lues une seule fois dans `.phases/config.yml`.
#[derive(Default)]
pub struct DisplayOverrides {
    entries: Vec<(String, String, String)>,
}

impl DisplayOverrides {
    fn find(&self, id: &str) -> Option<&(String, String, String)> {
        self.entries.iter().find(|(key, _, _)| key == id)
    }

    fn label(&self, id: &str) -> Option<String> {
        self.find(id)
            .map(|(_, label, _)| label.clone())
            .filter(|l| !l.is_empty())
    }

    fn icon(&self, id: &str) -> Option<String> {
        self.find(id)
            .map(|(_, _, icon)| icon.clone())
            .filter(|i| !i.is_empty())
    }
}

static DISPLAY: OnceLock<DisplayOverrides> = OnceLock::new();

fn display_overrides() -> &'static DisplayOverrides {
    DISPLAY.get_or_init(|| {
        crate::config::Config::load_opt()
            .map(|config| DisplayOverrides {
                entries: config
                    .statuses
                    .into_iter()
                    .map(|s| (s.id, s.label, s.icon))
                    .collect(),
            })
            .unwrap_or_default()
    })
}

/// Installe des surcharges explicites (tests, ou appelant qui a déjà sa
/// `Config` en main). Sans effet si les surcharges ont déjà été résolues.
pub fn set_display_overrides(statuses: Vec<(String, String, String)>) {
    let _ = DISPLAY.set(DisplayOverrides { entries: statuses });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour_sur_les_identifiants() {
        for status in PhaseStatus::ALL {
            assert_eq!(PhaseStatus::parse(status.as_str()), Some(*status));
        }
        for status in TaskStatus::ALL {
            assert_eq!(TaskStatus::parse(status.as_str()), Some(*status));
        }
    }

    #[test]
    fn identifiants_inconnus_rejetes() {
        assert_eq!(PhaseStatus::parse("cancelled"), None);
        assert_eq!(TaskStatus::parse("closed"), None);
        assert_eq!(PhaseStatus::parse(""), None);
    }

    #[test]
    fn serde_utilise_le_snake_case() {
        let yaml = serde_yaml::to_string(&TaskStatus::InProgress).unwrap();
        assert_eq!(yaml.trim(), "in_progress");
        let parsed: PhaseStatus = serde_yaml::from_str("closed").unwrap();
        assert_eq!(parsed, PhaseStatus::Closed);
    }

    #[test]
    fn terminal_couvre_abandon_et_fermeture() {
        assert!(TaskStatus::Cancelled.is_terminal());
        assert!(TaskStatus::Done.is_terminal());
        assert!(!TaskStatus::Blocked.is_terminal());
        assert!(PhaseStatus::Closed.is_terminal());
        assert!(!PhaseStatus::Closed.is_open());
    }
}
