//! Abandon d'une tâche (`task cancel`) et fermeture d'une phase (`close`).
//!
//! Sans ces deux commandes, une tâche abandonnée ne pouvait qu'être supprimée
//! — et disparaître de l'historique — ou marquée terminée, et les compteurs
//! mentaient. Une phase vidée par des déplacements ne pouvait être que `done`,
//! ce qui gonflait le nombre de phases livrées sans que rien ne l'ait été.

use std::fs;
use std::path::Path;
use colored::Colorize;

use crate::phase::{Note, Phase};
use crate::status::{PhaseStatus, TaskStatus};
use crate::utils::{resolve_phase_file, today};

/// Charge une phase en nommant la vraie cause si le fichier ne se lit pas.
fn load_phase(path: &Path) -> Result<Phase, String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("{} illisible: {}", path.display(), e))?;
    serde_yaml::from_str(&content)
        .map_err(|e| format!("{} illisible: {}", path.display(), e))
}

fn save_phase(path: &Path, phase: &Phase) -> Result<(), String> {
    let yaml = serde_yaml::to_string(phase)
        .map_err(|e| format!("Erreur sérialisation: {}", e))?;
    fs::write(path, yaml).map_err(|e| format!("Erreur écriture {}: {}", path.display(), e))
}

// ============================================================================
// task cancel
// ============================================================================

/// Abandonne une ou plusieurs tâches, avec une raison obligatoire.
pub fn cmd_task_cancel(task_ids: Vec<String>, reason: String) {
    if !Path::new(".phases").exists() {
        println!(
            "{} Roadmap non initialisée. Lance d'abord: {}",
            "Erreur:".red(),
            "roadmap init".yellow()
        );
        return;
    }

    if task_ids.is_empty() {
        println!("{} Aucune tâche spécifiée", "Erreur:".red());
        return;
    }

    if reason.trim().is_empty() {
        println!(
            "{} Une raison est obligatoire: {}",
            "Erreur:".red(),
            "--reason \"...\"".yellow()
        );
        return;
    }

    let date = today();
    let mut cancelled = 0;

    for task_id in &task_ids {
        let Some((_, phase_file)) = resolve_phase_file(task_id) else {
            println!("{} Phase pour tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
            continue;
        };

        let mut phase = match load_phase(&phase_file) {
            Ok(p) => p,
            Err(e) => {
                println!("{} {}", "Erreur:".red(), e);
                continue;
            }
        };

        // La tâche et ses sous-tâches : abandonner un parent sans ses enfants
        // laisserait des sous-tâches à faire sous une tâche abandonnée.
        let targets: Vec<String> = phase
            .tasks
            .iter()
            .filter(|t| t.id == *task_id || t.parent.as_deref() == Some(task_id.as_str()))
            .map(|t| t.id.clone())
            .collect();

        if targets.is_empty() {
            println!("{} Tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
            continue;
        }

        let mut deja = Vec::new();
        for task in phase.tasks.iter_mut().filter(|t| targets.contains(&t.id)) {
            if task.status.is_cancelled() {
                deja.push(task.id.clone());
                continue;
            }
            task.status = TaskStatus::Cancelled;
            task.resolution = Some(reason.clone());
            task.closed_at = Some(date.clone());
            task.completed_at = None;
        }

        phase.updated_at = date.clone();
        if let Err(e) = save_phase(&phase_file, &phase) {
            println!("{} {}", "Erreur:".red(), e);
            continue;
        }

        for id in &targets {
            if deja.contains(id) {
                println!("{} Tâche {} déjà abandonnée", "·".dimmed(), id.dimmed());
            } else {
                let suffixe = if id == task_id { "" } else { " (sous-tâche)" };
                println!(
                    "{} Tâche {} abandonnée{}",
                    TaskStatus::Cancelled.icon(),
                    id.cyan(),
                    suffixe.dimmed()
                );
                cancelled += 1;
            }
        }
    }

    if cancelled > 0 {
        println!("  {} {}", "Raison:".dimmed(), reason);
    }
}

// ============================================================================
// close
// ============================================================================

/// Ferme une phase : elle n'a pas été livrée, elle a été rangée.
pub fn cmd_close(
    id: String,
    reason: String,
    merged_into: Vec<String>,
    cancel_remaining: bool,
) {
    let phases_dir = Path::new(".phases");
    if !phases_dir.exists() {
        println!(
            "{} Roadmap non initialisée. Lance d'abord: {}",
            "Erreur:".red(),
            "roadmap init".yellow()
        );
        return;
    }

    if reason.trim().is_empty() {
        println!(
            "{} Une raison est obligatoire: {}",
            "Erreur:".red(),
            "--reason \"...\"".yellow()
        );
        return;
    }

    let phase_file = phases_dir.join(format!("phase-{}.yml", id));
    if !phase_file.exists() {
        println!("{} Phase {} non trouvée", "Erreur:".red(), id.yellow());
        return;
    }

    let mut phase = match load_phase(&phase_file) {
        Ok(p) => p,
        Err(e) => {
            println!("{} {}", "Erreur:".red(), e);
            return;
        }
    };

    if phase.status.is_closed() {
        println!("{} Phase {} déjà fermée", "·".dimmed(), id.cyan());
        return;
    }

    for cible in &merged_into {
        if !phases_dir.join(format!("phase-{}.yml", cible)).exists() {
            println!(
                "{} Phase {} (--merged-into) non trouvée",
                "Erreur:".red(),
                cible.yellow()
            );
            return;
        }
    }

    // Une phase fermée ne doit pas laisser derrière elle des tâches que `next`
    // et `report` continueraient de proposer.
    let restantes: Vec<String> = phase
        .tasks
        .iter()
        .filter(|t| !t.optional && t.status.is_open())
        .map(|t| format!("{} ({})", t.id, t.name))
        .collect();

    if !restantes.is_empty() && !cancel_remaining {
        println!(
            "{} Phase {} garde {} tâche(s) ni terminée(s) ni abandonnée(s):",
            "Erreur:".red(),
            id.yellow(),
            restantes.len()
        );
        for r in restantes.iter().take(10) {
            println!("   {} {}", "⬜".dimmed(), r);
        }
        if restantes.len() > 10 {
            println!("   ... et {} autres", restantes.len() - 10);
        }
        println!(
            "\n  Pour les abandonner avec la phase: {}",
            format!("roadmap close {} --reason \"...\" --cancel-remaining", id).yellow()
        );
        return;
    }

    let date = today();
    let mut abandonnees = 0;
    if cancel_remaining {
        for task in phase.tasks.iter_mut().filter(|t| t.status.is_open()) {
            task.status = TaskStatus::Cancelled;
            task.resolution = Some(reason.clone());
            task.closed_at = Some(date.clone());
            abandonnees += 1;
        }
    }

    phase.status = PhaseStatus::Closed;
    phase.resolution = Some(reason.clone());
    phase.closed_at = Some(date.clone());
    if !merged_into.is_empty() {
        phase.merged_into = merged_into.clone();
    }
    phase.updated_at = date.clone();

    if let Err(e) = save_phase(&phase_file, &phase) {
        println!("{} {}", "Erreur:".red(), e);
        return;
    }

    // Trace dans les phases qui reprennent le travail, pour que la lecture
    // d'une phase dise d'où lui vient son périmètre.
    for cible in &merged_into {
        let cible_file = phases_dir.join(format!("phase-{}.yml", cible));
        match load_phase(&cible_file) {
            Ok(mut p) => {
                p.notes.push(Note {
                    date: date.clone(),
                    content: format!(
                        "Reprend une partie de la phase {} ({}), fermée: {}",
                        phase.id, phase.name, reason
                    ),
                });
                p.updated_at = date.clone();
                if let Err(e) = save_phase(&cible_file, &p) {
                    println!("{} {}", "Attention:".yellow(), e);
                }
            }
            Err(e) => println!("{} {}", "Attention:".yellow(), e),
        }
    }

    println!(
        "{} Phase {} fermée — {}",
        PhaseStatus::Closed.icon(),
        id.cyan(),
        phase.name
    );
    println!("  {} {}", "Raison:".dimmed(), reason);
    if abandonnees > 0 {
        println!(
            "  {} {} tâche(s) abandonnée(s) avec la phase",
            TaskStatus::Cancelled.icon(),
            abandonnees
        );
    }
    if !merged_into.is_empty() {
        println!("  {} {}", "Reprise par:".dimmed(), merged_into.join(", ").cyan());
    }
}
