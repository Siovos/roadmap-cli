//! Status command

use std::fs;
use std::path::Path;
use colored::Colorize;
use crate::phase::Phase;
use crate::utils::today;
use crate::status::PhaseStatus;

/// Change le statut d'une ou plusieurs phases.
///
/// `closed` passe par `roadmap close`, qui exige une raison : une phase fermée
/// sans raison ne dit pas si elle a été abandonnée, vidée par des
/// déplacements, ou rendue à une autre équipe.
pub fn cmd_status(ids: Vec<String>, status: String) {
    let phases_dir = Path::new(".phases");

    if !phases_dir.exists() {
        println!(
            "{} Roadmap non initialisée. Lance d'abord: {}",
            "Erreur:".red(),
            "roadmap init".yellow()
        );
        return;
    }

    if ids.is_empty() {
        println!("{} Aucune phase spécifiée", "Erreur:".red());
        return;
    }

    let new_status = match PhaseStatus::parse(&status) {
        Some(s) => s,
        None => {
            println!(
                "{} Statut invalide. Valeurs possibles: {}",
                "Erreur:".red(),
                PhaseStatus::valid_values().yellow()
            );
            return;
        }
    };

    if new_status.is_closed() {
        println!(
            "{} Fermer une phase demande une raison: {}",
            "Erreur:".red(),
            format!("roadmap close {} --reason \"...\"", ids[0]).yellow()
        );
        return;
    }

    // Tout est vérifié avant la première écriture : un identifiant fautif au
    // milieu du lot ne doit pas laisser la moitié des phases changées.
    let mut cibles: Vec<(String, std::path::PathBuf, Phase)> = Vec::new();
    for id in &ids {
        let phase_file = phases_dir.join(format!("phase-{}.yml", id));
        if !phase_file.exists() {
            println!("{} Phase {} non trouvée", "Erreur:".red(), id.yellow());
            println!("  {}", "Aucun statut changé.".dimmed());
            return;
        }

        let content = match fs::read_to_string(&phase_file) {
            Ok(c) => c,
            Err(e) => {
                println!("{} {} illisible: {}", "Erreur:".red(), phase_file.display(), e);
                println!("  {}", "Aucun statut changé.".dimmed());
                return;
            }
        };

        match serde_yaml::from_str::<Phase>(&content) {
            Ok(p) => cibles.push((id.clone(), phase_file, p)),
            Err(e) => {
                println!("{} {} illisible: {}", "Erreur:".red(), phase_file.display(), e);
                println!("  {}", "Aucun statut changé.".dimmed());
                return;
            }
        }
    }

    let date = today();
    for (id, phase_file, mut phase) in cibles {
        let old_status = phase.status;
        if old_status == new_status {
            println!(
                "{} Phase {} déjà en {}",
                "·".dimmed(),
                id.dimmed(),
                new_status.as_str().dimmed()
            );
            continue;
        }

        // Rouvrir une phase fermée doit effacer sa fermeture, sinon elle garde
        // une raison et une date qui ne correspondent plus à son statut.
        if old_status.is_closed() {
            phase.resolution = None;
            phase.closed_at = None;
            phase.merged_into.clear();
        }

        phase.status = new_status;
        phase.updated_at = date.clone();

        let yaml = match serde_yaml::to_string(&phase) {
            Ok(y) => y,
            Err(e) => {
                println!("{} Erreur sérialisation: {}", "Erreur:".red(), e);
                continue;
            }
        };
        if let Err(e) = fs::write(&phase_file, yaml) {
            println!("{} {}", "Erreur:".red(), e);
            continue;
        }

        println!(
            "{} Phase {} : {} → {}",
            new_status.icon(),
            id.cyan(),
            old_status.as_str().dimmed(),
            new_status.as_str().green()
        );
    }
}
