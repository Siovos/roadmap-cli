//! Task management commands

use std::fs;
use std::path::Path;
use colored::Colorize;
use crate::phase::{Note, Phase, Task};
use crate::utils::{today, resolve_phase_file};
use crate::status::{PhaseStatus, TaskStatus};

pub fn cmd_task_add(phase_id: String, name: String, description: Option<String>, edit: bool, parent: Option<String>, optional: bool, files: Option<Vec<String>>, tags: Option<Vec<String>>, assignee: Option<String>, due: Option<String>) {
    let phases_dir = Path::new(".phases");

    if !phases_dir.exists() {
        println!(
            "{} Roadmap non initialisée. Lance d'abord: {}",
            "Erreur:".red(),
            "roadmap init".yellow()
        );
        return;
    }

    let phase_file = phases_dir.join(format!("phase-{}.yml", phase_id));
    if !phase_file.exists() {
        println!("{} Phase {} non trouvée", "Erreur:".red(), phase_id.yellow());
        return;
    }

    let content = match fs::read_to_string(&phase_file) {
        Ok(c) => c,
        Err(e) => {
            println!("{} {}", "Erreur:".red(), e);
            return;
        }
    };

    let mut phase: Phase = match serde_yaml::from_str(&content) {
        Ok(p) => p,
        Err(e) => {
            println!("{} YAML invalide: {}", "Erreur:".red(), e);
            return;
        }
    };

    let task_id = if let Some(ref parent_id) = parent {
        if !phase.tasks.iter().any(|t| t.id == *parent_id) {
            println!(
                "{} Tâche parente {} non trouvée",
                "Erreur:".red(),
                parent_id.yellow()
            );
            return;
        }
        let count = phase.tasks.iter().filter(|t| t.parent.as_ref() == Some(parent_id)).count();
        format!("{}.{}", parent_id, count + 1)
    } else {
        let existing_ids: Vec<&str> = phase.tasks.iter()
            .filter(|t| t.parent.is_none())
            .map(|t| t.id.as_str())
            .collect();
        let sub_phase_ids: Vec<String> = fs::read_dir(phases_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with(&format!("phase-{}", phase_id)) && name.ends_with(".yml") {
                    let id = name.trim_start_matches("phase-").trim_end_matches(".yml").to_string();
                    if id != phase_id { Some(id) } else { None }
                } else {
                    None
                }
            })
            .collect();
        let mut n = existing_ids.len() + 1;
        loop {
            let candidate = format!("{}.{}", phase_id, n);
            if !existing_ids.contains(&candidate.as_str()) && !sub_phase_ids.contains(&candidate) {
                break candidate;
            }
            n += 1;
        }
    };

    let description = if edit {
        match open_editor_for_description(&name, description.as_deref()) {
            Some(desc) if !desc.is_empty() => Some(desc),
            Some(_) => None,
            None => {
                println!("{} Édition annulée", "✗".red());
                return;
            }
        }
    } else {
        description
    };

    let task = Task {
        description,
        parent,
        optional,
        files: files.unwrap_or_default(),
        tags: tags.unwrap_or_default(),
        assignee,
        due,
        ..Task::new(task_id.clone(), name.clone())
    };

    phase.tasks.push(task);
    phase.updated_at = today();

    let yaml = serde_yaml::to_string(&phase).expect("Erreur sérialisation");
    if let Err(e) = fs::write(&phase_file, yaml) {
        println!("{} {}", "Erreur:".red(), e);
        return;
    }

    println!(
        "{} Tâche {} ajoutée à la phase {}",
        "✓".green(),
        task_id.cyan(),
        phase_id.cyan()
    );
}

pub fn cmd_task_done(task_ids: Vec<String>) {
    for task_id in &task_ids {
        update_task_status(task_id, TaskStatus::Done);
    }
}

pub fn cmd_task_start(task_ids: Vec<String>) {
    for task_id in &task_ids {
        update_task_status(task_id, TaskStatus::InProgress);
    }
}

fn update_task_status(task_id: &str, new_status: TaskStatus) {
    let phases_dir = Path::new(".phases");

    if !phases_dir.exists() {
        println!(
            "{} Roadmap non initialisée. Lance d'abord: {}",
            "Erreur:".red(),
            "roadmap init".yellow()
        );
        return;
    }

    let (phase_id, phase_file) = match resolve_phase_file(task_id) {
        Some(r) => r,
        None => {
            println!("{} Phase pour tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
            return;
        }
    };

    let content = match fs::read_to_string(&phase_file) {
        Ok(c) => c,
        Err(e) => {
            println!("{} {}", "Erreur:".red(), e);
            return;
        }
    };

    let mut phase: Phase = match serde_yaml::from_str(&content) {
        Ok(p) => p,
        Err(e) => {
            println!("{} YAML invalide: {}", "Erreur:".red(), e);
            return;
        }
    };

    let mut found = false;
    for task in &mut phase.tasks {
        if task.id == task_id {
            task.status = new_status;
            if new_status.is_done() {
                task.completed_at = Some(today());
            }
            found = true;
            break;
        }
    }

    if !found {
        println!("{} Tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
        return;
    }

    phase.updated_at = today();

    let yaml = serde_yaml::to_string(&phase).expect("Erreur sérialisation");
    if let Err(e) = fs::write(&phase_file, yaml) {
        println!("{} {}", "Erreur:".red(), e);
        return;
    }

    println!(
        "{} Tâche {} marquée comme {}",
        new_status.icon(),
        task_id.cyan(),
        new_status.label().green()
    );

    // Passage automatique de la phase en `done`.
    //
    // Une tâche abandonnée ne bloque pas le passage — le travail restant est
    // bien clos — mais elle ne vaut pas livraison : si *rien* n'a été fait,
    // la phase n'a pas été livrée, elle doit être fermée à la main.
    if new_status.is_done() {
        let requises: Vec<_> = phase.tasks.iter().filter(|t| !t.optional).collect();
        let all_done = requises.iter().all(|t| t.status.is_terminal())
            && requises.iter().any(|t| t.status.is_done());

        if all_done && !phase.tasks.is_empty() && !phase.status.is_terminal() {
            let content = fs::read_to_string(&phase_file).expect("Erreur lecture");
            let mut phase: Phase = serde_yaml::from_str(&content).expect("YAML invalide");
            let old_status = phase.status;
            phase.status = PhaseStatus::Done;
            phase.updated_at = today();
            let yaml = serde_yaml::to_string(&phase).expect("Erreur sérialisation");
            fs::write(&phase_file, yaml).expect("Erreur écriture");
            println!(
                "  {} Phase {} auto-terminée ({} → done)",
                "✅",
                phase_id.cyan(),
                old_status.as_str().dimmed()
            );
        }
    }
}

pub fn cmd_task_edit(
    task_id: String,
    name: Option<String>,
    description: Option<String>,
    optional: Option<bool>,
    files: Option<Vec<String>>,
    tags: Option<Vec<String>>,
    assignee: Option<String>,
    due: Option<String>,
) {
    if name.is_none() && description.is_none() && optional.is_none() && files.is_none() && tags.is_none() && assignee.is_none() && due.is_none() {
        println!(
            "{} Spécifie au moins --name, --description, --optional, --files, --tag, --assignee ou --due",
            "Erreur:".red()
        );
        return;
    }

    let phases_dir = Path::new(".phases");

    if !phases_dir.exists() {
        println!(
            "{} Roadmap non initialisée. Lance d'abord: {}",
            "Erreur:".red(),
            "roadmap init".yellow()
        );
        return;
    }

    let (_phase_id, phase_file) = match resolve_phase_file(&task_id) {
        Some(r) => r,
        None => {
            println!("{} Phase pour tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
            return;
        }
    };

    let content = match fs::read_to_string(&phase_file) {
        Ok(c) => c,
        Err(e) => {
            println!("{} {}", "Erreur:".red(), e);
            return;
        }
    };

    let mut phase: Phase = match serde_yaml::from_str(&content) {
        Ok(p) => p,
        Err(e) => {
            println!("{} YAML invalide: {}", "Erreur:".red(), e);
            return;
        }
    };

    let mut found = false;
    let mut changes = Vec::new();

    for task in &mut phase.tasks {
        if task.id == task_id {
            if let Some(ref new_name) = name {
                changes.push(format!("nom: {}", new_name));
                task.name = new_name.clone();
            }
            if let Some(ref new_desc) = description {
                changes.push(format!("description: {}", new_desc));
                task.description = Some(new_desc.clone());
            }
            if let Some(opt) = optional {
                changes.push(format!("optionnel: {}", opt));
                task.optional = opt;
            }
            if let Some(ref new_files) = files {
                changes.push(format!("fichiers: {}", new_files.join(", ")));
                task.files = new_files.clone();
            }
            if let Some(ref new_tags) = tags {
                changes.push(format!("tags: {}", new_tags.join(", ")));
                task.tags = new_tags.clone();
            }
            if let Some(ref new_assignee) = assignee {
                changes.push(format!("assignee: {}", new_assignee));
                task.assignee = Some(new_assignee.clone());
            }
            if let Some(ref new_due) = due {
                changes.push(format!("due: {}", new_due));
                task.due = Some(new_due.clone());
            }
            found = true;
            break;
        }
    }

    if !found {
        println!("{} Tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
        return;
    }

    phase.updated_at = today();

    let yaml = serde_yaml::to_string(&phase).expect("Erreur sérialisation");
    if let Err(e) = fs::write(&phase_file, yaml) {
        println!("{} {}", "Erreur:".red(), e);
        return;
    }

    println!(
        "{} Tâche {} modifiée: {}",
        "✓".green(),
        task_id.cyan(),
        changes.join(", ")
    );
}

/// Déplace une ou plusieurs tâches vers une autre phase.
///
/// Trois choses que l'ancienne version ne faisait pas :
/// - elle renumérotait sans trace, et la documentation comme les notes des
///   phases citaient des numéros devenus introuvables ;
/// - elle laissait les sous-tâches derrière elle, avec un parent inexistant ;
/// - elle ne réécrivait pas les `blocks` / `blocked_by` des autres phases,
///   qui pointaient dans le vide.
pub fn cmd_task_move(task_ids: Vec<String>, to_phase: String) {
    let phases_dir = Path::new(".phases");

    if !phases_dir.exists() {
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

    let dest_file = phases_dir.join(format!("phase-{}.yml", to_phase));
    if !dest_file.exists() {
        println!(
            "{} Phase destination {} non trouvée",
            "Erreur:".red(),
            to_phase.yellow()
        );
        return;
    }

    // Toutes les renumérotations d'abord, l'écriture ensuite : un échec à
    // mi-parcours ne doit pas laisser une moitié de déplacement.
    let mut renommages: Vec<(String, String)> = Vec::new();
    let mut deplacees: Vec<(String, String, String)> = Vec::new();

    for task_id in &task_ids {
        let Some((source_phase_id, source_file)) = resolve_phase_file(task_id) else {
            println!("{} Phase pour tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
            return;
        };

        if source_phase_id == to_phase {
            println!(
                "{} Tâche {} est déjà dans la phase {}",
                "Erreur:".red(),
                task_id.yellow(),
                to_phase.yellow()
            );
            return;
        }

        let mut source_phase = match load_phase_or_report(&source_file) {
            Some(p) => p,
            None => return,
        };
        let mut dest_phase = match load_phase_or_report(&dest_file) {
            Some(p) => p,
            None => return,
        };

        let Some(index) = source_phase.tasks.iter().position(|t| t.id == *task_id) else {
            println!("{} Tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
            return;
        };

        if source_phase.tasks[index].parent.is_some() {
            println!(
                "{} Tâche {} est une sous-tâche : déplace son parent",
                "Erreur:".red(),
                task_id.yellow()
            );
            return;
        }

        let new_task_id = prochain_id_libre(phases_dir, &to_phase, &dest_phase);

        // Les sous-tâches suivent, et sont renumérotées sous le nouveau parent :
        // les laisser derrière avec `parent: <id déplacé>` les rendait orphelines.
        let enfants: Vec<String> = source_phase
            .tasks
            .iter()
            .filter(|t| t.parent.as_deref() == Some(task_id.as_str()))
            .map(|t| t.id.clone())
            .collect();

        let mut task = source_phase.tasks.remove(index);
        task.moved_from.push(task_id.clone());
        let mut nouvelles = vec![Task {
            id: new_task_id.clone(),
            parent: None,
            ..task
        }];
        renommages.push((task_id.clone(), new_task_id.clone()));

        for (rang, enfant_id) in enfants.iter().enumerate() {
            let pos = source_phase.tasks.iter().position(|t| t.id == *enfant_id).unwrap();
            let mut enfant = source_phase.tasks.remove(pos);
            let nouveau = format!("{}.{}", new_task_id, rang + 1);
            enfant.moved_from.push(enfant_id.clone());
            nouvelles.push(Task {
                id: nouveau.clone(),
                parent: Some(new_task_id.clone()),
                ..enfant
            });
            renommages.push((enfant_id.clone(), nouveau));
        }

        let noms: Vec<String> = nouvelles.iter().map(|t| t.name.clone()).collect();
        dest_phase.tasks.extend(nouvelles);

        let date = today();
        // Une note dans la phase d'origine : sans elle, rien ne dit où la tâche
        // est partie quand on relit l'ancienne phase.
        source_phase.notes.push(Note {
            date: date.clone(),
            content: format!(
                "{} ({}) déplacée vers {}",
                task_id, noms[0], new_task_id
            ),
        });
        source_phase.updated_at = date.clone();
        dest_phase.updated_at = date;

        if let Err(e) = ecrire_phase(&source_file, &source_phase) {
            println!("{} {}", "Erreur:".red(), e);
            return;
        }
        if let Err(e) = ecrire_phase(&dest_file, &dest_phase) {
            println!("{} {}", "Erreur:".red(), e);
            return;
        }

        deplacees.push((task_id.clone(), new_task_id, noms[0].clone()));
    }

    let reecrites = reecrire_dependances(phases_dir, &renommages);

    for (ancien, nouveau, nom) in &deplacees {
        println!(
            "{} {} ({}) → {} (nouvel ID: {})",
            "✓".green(),
            ancien.cyan(),
            nom.dimmed(),
            to_phase.cyan(),
            nouveau.green()
        );
    }
    let enfants = renommages.len() - deplacees.len();
    if enfants > 0 {
        println!("  {} {} sous-tâche(s) déplacée(s) avec", "↳".dimmed(), enfants);
    }
    if reecrites > 0 {
        println!(
            "  {} {} dépendance(s) réécrite(s) dans les autres phases",
            "↻".dimmed(),
            reecrites
        );
    }
}

/// Charge une phase, en nommant le fichier fautif plutôt qu'en paniquant.
fn load_phase_or_report(path: &Path) -> Option<Phase> {
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            println!("{} {} illisible: {}", "Erreur:".red(), path.display(), e);
            return None;
        }
    };
    match serde_yaml::from_str(&content) {
        Ok(p) => Some(p),
        Err(e) => {
            println!("{} {} illisible: {}", "Erreur:".red(), path.display(), e);
            None
        }
    }
}

fn ecrire_phase(path: &Path, phase: &Phase) -> Result<(), String> {
    let yaml = serde_yaml::to_string(phase)
        .map_err(|e| format!("Erreur sérialisation: {}", e))?;
    fs::write(path, yaml).map_err(|e| format!("Erreur écriture {}: {}", path.display(), e))
}

/// Premier numéro libre dans une phase, en évitant ceux qu'une sous-phase
/// occupe déjà (`phase-9.1.yml` interdit la tâche `9.1`).
fn prochain_id_libre(phases_dir: &Path, phase_id: &str, phase: &Phase) -> String {
    let pris: Vec<&str> = phase
        .tasks
        .iter()
        .filter(|t| t.parent.is_none())
        .map(|t| t.id.as_str())
        .collect();

    let sous_phases: Vec<String> = fs::read_dir(phases_dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    let prefixe = format!("phase-{}", phase_id);
                    if name.starts_with(&prefixe) && name.ends_with(".yml") {
                        let id = name
                            .trim_start_matches("phase-")
                            .trim_end_matches(".yml")
                            .to_string();
                        if id != phase_id { Some(id) } else { None }
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let mut n = pris.len() + 1;
    loop {
        let candidat = format!("{}.{}", phase_id, n);
        if !pris.contains(&candidat.as_str()) && !sous_phases.contains(&candidat) {
            return candidat;
        }
        n += 1;
    }
}

/// Réécrit `blocks` et `blocked_by` dans **toutes** les phases.
///
/// Les dépendances traversent les phases : se limiter à la source et à la
/// destination laissait des numéros pointant dans le vide ailleurs.
fn reecrire_dependances(phases_dir: &Path, renommages: &[(String, String)]) -> usize {
    if renommages.is_empty() {
        return 0;
    }

    let Ok(entries) = fs::read_dir(phases_dir) else {
        return 0;
    };

    let mut total = 0;
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("phase-") || !name.ends_with(".yml") {
            continue;
        }

        let Some(mut phase) = load_phase_or_report(&path) else {
            continue;
        };

        let mut change = 0;
        for task in &mut phase.tasks {
            for dep in task.blocks.iter_mut().chain(task.blocked_by.iter_mut()) {
                if let Some((_, nouveau)) = renommages.iter().find(|(ancien, _)| ancien == dep) {
                    *dep = nouveau.clone();
                    change += 1;
                }
            }
        }

        if change > 0 {
            phase.updated_at = today();
            if let Err(e) = ecrire_phase(&path, &phase) {
                println!("{} {}", "Attention:".yellow(), e);
            } else {
                total += change;
            }
        }
    }
    total
}

pub fn cmd_task_blocks(task_id: String, blocked_id: String) {
    let phases_dir = Path::new(".phases");

    if !phases_dir.exists() {
        println!(
            "{} Roadmap non initialisée. Lance d'abord: {}",
            "Erreur:".red(),
            "roadmap init".yellow()
        );
        return;
    }

    let (task_phase_id, task_phase_file) = match resolve_phase_file(&task_id) {
        Some(r) => r,
        None => {
            println!("{} Phase pour tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
            return;
        }
    };
    let (blocked_phase_id, blocked_phase_file) = match resolve_phase_file(&blocked_id) {
        Some(r) => r,
        None => {
            println!("{} Phase pour tâche {} non trouvée", "Erreur:".red(), blocked_id.yellow());
            return;
        }
    };

    let content = fs::read_to_string(&task_phase_file).expect("Erreur lecture");
    let mut task_phase: Phase = serde_yaml::from_str(&content).expect("YAML invalide");

    let mut task_found = false;
    for task in &mut task_phase.tasks {
        if task.id == task_id {
            if !task.blocks.contains(&blocked_id) {
                task.blocks.push(blocked_id.clone());
            }
            task_found = true;
            break;
        }
    }

    if !task_found {
        println!("{} Tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
        return;
    }

    task_phase.updated_at = today();
    let yaml = serde_yaml::to_string(&task_phase).expect("Erreur sérialisation");
    fs::write(&task_phase_file, yaml).expect("Erreur écriture");

    if task_phase_id == blocked_phase_id {
        let content = fs::read_to_string(&task_phase_file).expect("Erreur lecture");
        let mut phase: Phase = serde_yaml::from_str(&content).expect("YAML invalide");

        for task in &mut phase.tasks {
            if task.id == blocked_id {
                if !task.blocked_by.contains(&task_id) {
                    task.blocked_by.push(task_id.clone());
                }
                break;
            }
        }

        phase.updated_at = today();
        let yaml = serde_yaml::to_string(&phase).expect("Erreur sérialisation");
        fs::write(&task_phase_file, yaml).expect("Erreur écriture");
    } else {
        let content = fs::read_to_string(&blocked_phase_file).expect("Erreur lecture");
        let mut blocked_phase: Phase = serde_yaml::from_str(&content).expect("YAML invalide");

        let mut blocked_found = false;
        for task in &mut blocked_phase.tasks {
            if task.id == blocked_id {
                if !task.blocked_by.contains(&task_id) {
                    task.blocked_by.push(task_id.clone());
                }
                blocked_found = true;
                break;
            }
        }

        if !blocked_found {
            println!("{} Tâche {} non trouvée", "Erreur:".red(), blocked_id.yellow());
            return;
        }

        blocked_phase.updated_at = today();
        let yaml = serde_yaml::to_string(&blocked_phase).expect("Erreur sérialisation");
        fs::write(&blocked_phase_file, yaml).expect("Erreur écriture");
    }

    println!(
        "{} {} bloque maintenant {}",
        "🔗".green(),
        task_id.cyan(),
        blocked_id.cyan()
    );
}

pub fn cmd_task_unblocks(task_id: String, blocked_id: String) {
    let phases_dir = Path::new(".phases");

    if !phases_dir.exists() {
        println!(
            "{} Roadmap non initialisée. Lance d'abord: {}",
            "Erreur:".red(),
            "roadmap init".yellow()
        );
        return;
    }

    let (task_phase_id, task_phase_file) = match resolve_phase_file(&task_id) {
        Some(r) => r,
        None => {
            println!("{} Phase pour tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
            return;
        }
    };
    let (blocked_phase_id, blocked_phase_file) = match resolve_phase_file(&blocked_id) {
        Some(r) => r,
        None => {
            println!("{} Phase pour tâche {} non trouvée", "Erreur:".red(), blocked_id.yellow());
            return;
        }
    };

    let content = fs::read_to_string(&task_phase_file).expect("Erreur lecture");
    let mut task_phase: Phase = serde_yaml::from_str(&content).expect("YAML invalide");

    for task in &mut task_phase.tasks {
        if task.id == task_id {
            task.blocks.retain(|id| id != &blocked_id);
            break;
        }
    }

    task_phase.updated_at = today();
    let yaml = serde_yaml::to_string(&task_phase).expect("Erreur sérialisation");
    fs::write(&task_phase_file, yaml).expect("Erreur écriture");

    if task_phase_id == blocked_phase_id {
        let content = fs::read_to_string(&task_phase_file).expect("Erreur lecture");
        let mut phase: Phase = serde_yaml::from_str(&content).expect("YAML invalide");

        for task in &mut phase.tasks {
            if task.id == blocked_id {
                task.blocked_by.retain(|id| id != &task_id);
                break;
            }
        }

        phase.updated_at = today();
        let yaml = serde_yaml::to_string(&phase).expect("Erreur sérialisation");
        fs::write(&task_phase_file, yaml).expect("Erreur écriture");
    } else {
        if blocked_phase_file.exists() {
            let content = fs::read_to_string(&blocked_phase_file).expect("Erreur lecture");
            let mut blocked_phase: Phase = serde_yaml::from_str(&content).expect("YAML invalide");

            for task in &mut blocked_phase.tasks {
                if task.id == blocked_id {
                    task.blocked_by.retain(|id| id != &task_id);
                    break;
                }
            }

            blocked_phase.updated_at = today();
            let yaml = serde_yaml::to_string(&blocked_phase).expect("Erreur sérialisation");
            fs::write(&blocked_phase_file, yaml).expect("Erreur écriture");
        }
    }

    println!(
        "{} {} ne bloque plus {}",
        "🔓",
        task_id.cyan(),
        blocked_id.cyan()
    );
}

pub fn cmd_task_remove(task_ids: Vec<String>, skip_confirm: bool) {
    let phases_dir = Path::new(".phases");

    if !phases_dir.exists() {
        println!(
            "{} Roadmap non initialisée. Lance d'abord: {}",
            "Erreur:".red(),
            "roadmap init".yellow()
        );
        return;
    }

    for task_id in &task_ids {
        let (_phase_id, phase_file) = match resolve_phase_file(task_id) {
            Some(r) => r,
            None => {
                println!("{} Phase pour tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
                continue;
            }
        };

        let content = match fs::read_to_string(&phase_file) {
            Ok(c) => c,
            Err(e) => {
                println!("{} {}", "Erreur:".red(), e);
                continue;
            }
        };

        let mut phase: Phase = match serde_yaml::from_str(&content) {
            Ok(p) => p,
            Err(e) => {
                println!("{} YAML invalide: {}", "Erreur:".red(), e);
                continue;
            }
        };

        let task = match phase.tasks.iter().find(|t| t.id == *task_id) {
            Some(t) => t,
            None => {
                println!("{} Tâche {} non trouvée", "Erreur:".red(), task_id.yellow());
                continue;
            }
        };

        let has_children = phase.tasks.iter().any(|t| t.parent.as_deref() == Some(task_id));
        let child_count = phase.tasks.iter().filter(|t| t.parent.as_deref() == Some(task_id)).count();

        if !skip_confirm {
            if has_children {
                println!(
                    "Supprimer {} ({}) et ses {} sous-tâche(s) ? [y/N]",
                    task_id.cyan(),
                    task.name,
                    child_count
                );
            } else {
                println!(
                    "Supprimer {} ({}) ? [y/N]",
                    task_id.cyan(),
                    task.name
                );
            }

            let mut input = String::new();
            if std::io::stdin().read_line(&mut input).is_err() || !input.trim().eq_ignore_ascii_case("y") {
                println!("{}", "Annulé".dimmed());
                continue;
            }
        }

        let removed_ids: Vec<String> = if has_children {
            let mut ids = vec![task_id.clone()];
            collect_child_ids(&phase.tasks, task_id, &mut ids);
            ids
        } else {
            vec![task_id.clone()]
        };

        let blocks_to_clean: Vec<(String, Vec<String>)> = phase.tasks.iter()
            .filter(|t| removed_ids.contains(&t.id))
            .flat_map(|t| {
                t.blocks.iter().map(|b| (b.clone(), vec![t.id.clone()]))
            })
            .collect();

        phase.tasks.retain(|t| !removed_ids.contains(&t.id));

        for task in &mut phase.tasks {
            task.blocked_by.retain(|id| !removed_ids.contains(id));
            task.blocks.retain(|id| !removed_ids.contains(id));
        }

        phase.updated_at = today();

        let yaml = serde_yaml::to_string(&phase).expect("Erreur sérialisation");
        if let Err(e) = fs::write(&phase_file, yaml) {
            println!("{} {}", "Erreur:".red(), e);
            continue;
        }

        // Clean blocked_by references in other phase files
        for (blocked_id, blocker_ids) in &blocks_to_clean {
            if let Some((_, other_file)) = resolve_phase_file(blocked_id) {
                if other_file != phase_file {
                    if let Ok(c) = fs::read_to_string(&other_file) {
                        if let Ok(mut other_phase) = serde_yaml::from_str::<Phase>(&c) {
                            let mut changed = false;
                            for t in &mut other_phase.tasks {
                                if t.id == *blocked_id {
                                    let before = t.blocked_by.len();
                                    t.blocked_by.retain(|id| !blocker_ids.contains(id));
                                    if t.blocked_by.len() != before {
                                        changed = true;
                                    }
                                }
                            }
                            if changed {
                                other_phase.updated_at = today();
                                let y = serde_yaml::to_string(&other_phase).expect("Erreur sérialisation");
                                fs::write(&other_file, y).ok();
                            }
                        }
                    }
                }
            }
        }

        if removed_ids.len() > 1 {
            println!(
                "{} Tâche {} et {} sous-tâche(s) supprimées",
                "✓".green(),
                task_id.cyan(),
                removed_ids.len() - 1
            );
        } else {
            println!("{} Tâche {} supprimée", "✓".green(), task_id.cyan());
        }
    }
}

fn collect_child_ids(tasks: &[Task], parent_id: &str, ids: &mut Vec<String>) {
    for task in tasks {
        if task.parent.as_deref() == Some(parent_id) {
            ids.push(task.id.clone());
            collect_child_ids(tasks, &task.id, ids);
        }
    }
}

fn open_editor_for_description(name: &str, existing: Option<&str>) -> Option<String> {
    let editor = std::env::var("EDITOR")
        .or_else(|_| std::env::var("VISUAL"))
        .unwrap_or_else(|_| "vi".to_string());

    let template = format!(
        "# Description pour: {}\n# Les lignes commençant par # seront ignorées.\n# Sauvegardez et quittez pour valider, fichier vide pour annuler.\n\n{}",
        name,
        existing.unwrap_or("")
    );

    let tmp = match tempfile::Builder::new().suffix(".md").tempfile() {
        Ok(f) => f,
        Err(_) => return None,
    };

    if fs::write(tmp.path(), &template).is_err() {
        return None;
    }

    let status = std::process::Command::new(&editor)
        .arg(tmp.path())
        .status();

    match status {
        Ok(s) if s.success() => {}
        _ => return None,
    }

    let content = fs::read_to_string(tmp.path()).ok()?;
    let result: String = content
        .lines()
        .filter(|l| !l.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string();

    Some(result)
}
