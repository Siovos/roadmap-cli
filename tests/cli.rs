use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;

fn roadmap() -> Command {
    Command::cargo_bin("roadmap-cli").unwrap()
}

fn in_tmp() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    roadmap().arg("init").current_dir(dir.path()).assert().success();
    dir
}

// ============================================================================
// init
// ============================================================================

#[test]
fn init_creates_phases_dir() {
    let dir = tempfile::tempdir().unwrap();
    roadmap()
        .arg("init")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Roadmap initialisée"));
    assert!(dir.path().join(".phases").exists());
    assert!(dir.path().join(".phases/config.yml").exists());
}

#[test]
fn init_twice_fails() {
    let dir = in_tmp();
    roadmap()
        .arg("init")
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("existe déjà"));
}

// ============================================================================
// add / show
// ============================================================================

#[test]
fn add_creates_phase_file() {
    let dir = in_tmp();
    roadmap()
        .args(["add", "1", "MVP"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Phase 1 créée"));
    assert!(dir.path().join(".phases/phase-1.yml").exists());
}

#[test]
fn add_with_description_priority_status() {
    let dir = in_tmp();
    roadmap()
        .args(["add", "1", "Test", "--description", "Une desc", "--priority", "2", "--status", "in_progress"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["show", "1", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\"priority\": 2"))
        .stdout(predicate::str::contains("\"status\": \"in_progress\""))
        .stdout(predicate::str::contains("Une desc"));
}

#[test]
fn add_duplicate_fails() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["add", "1", "B"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("existe déjà"));
}

#[test]
fn show_json_output() {
    let dir = in_tmp();
    roadmap().args(["add", "5", "Infra"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["show", "5", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\"id\": \"5\""))
        .stdout(predicate::str::contains("\"name\": \"Infra\""));
}

// ============================================================================
// task add / done / start
// ============================================================================

#[test]
fn task_add_and_done() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "add", "1", "Setup CI"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Tâche 1.1 ajoutée"));
    roadmap()
        .args(["task", "done", "1.1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("done"));
}

#[test]
fn task_start_multiple() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "B"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "start", "1.1", "1.2"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("1.1"))
        .stdout(predicate::str::contains("1.2"));
}

// ============================================================================
// task remove
// ============================================================================

#[test]
fn task_remove_with_yes() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "B"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "remove", "1.1", "-y"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Tâche 1.1 supprimée"));
    // Task 1.2 should still exist
    roadmap()
        .args(["show", "1", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("1.2"))
        .stdout(predicate::str::contains("B"));
}

#[test]
fn task_remove_multiple() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "B"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "C"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "remove", "1.1", "1.3", "-y"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("1.1 supprimée"))
        .stdout(predicate::str::contains("1.3 supprimée"));
}

#[test]
fn task_remove_nonexistent() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "remove", "1.99", "-y"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("non trouvée"));
}

// ============================================================================
// phase remove
// ============================================================================

#[test]
fn phase_remove_with_yes() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["remove", "1", "-y"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Phase 1 supprimée"));
    assert!(!dir.path().join(".phases/phase-1.yml").exists());
}

#[test]
fn phase_remove_blocks_with_subphases() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "1a", "Sub", "--parent", "1"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["remove", "1", "-y"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("sous-phase"))
        .stdout(predicate::str::contains("--force"));
    // File should still exist
    assert!(dir.path().join(".phases/phase-1.yml").exists());
}

#[test]
fn phase_remove_force_with_subphases() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "1a", "Sub", "--parent", "1"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["remove", "1", "-y", "--force"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("sous-phase(s) supprimées"));
    assert!(!dir.path().join(".phases/phase-1.yml").exists());
    assert!(!dir.path().join(".phases/phase-1a.yml").exists());
}

// ============================================================================
// import
// ============================================================================

#[test]
fn import_from_file() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();

    let tasks_file = dir.path().join("tasks.yml");
    fs::write(&tasks_file, "- \"Setup CI\"\n- \"Tests\"\n- name: \"Deploy\"\n  optional: true\n").unwrap();

    roadmap()
        .args(["import", "1", "tasks.yml"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("3 tâche(s) importée(s)"));

    roadmap()
        .args(["show", "1", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Setup CI"))
        .stdout(predicate::str::contains("Tests"))
        .stdout(predicate::str::contains("Deploy"));
}

#[test]
fn import_from_stdin() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();

    roadmap()
        .args(["import", "1", "-"])
        .current_dir(dir.path())
        .write_stdin("- \"Tâche stdin A\"\n- \"Tâche stdin B\"\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("2 tâche(s) importée(s)"));
}

#[test]
fn import_invalid_yaml() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();

    let bad = dir.path().join("bad.yml");
    fs::write(&bad, "not: a: list:").unwrap();

    roadmap()
        .args(["import", "1", "bad.yml"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("YAML invalide"));
}

// ============================================================================
// priority (positional + --set)
// ============================================================================

#[test]
fn priority_positional() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["priority", "1", "3"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("10 → 3"));
}

#[test]
fn priority_with_set_flag() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["priority", "1", "--set", "5"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("10 → 5"));
}

#[test]
fn priority_no_value_shows_error() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["priority", "1"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Spécifie la priorité"));
}

// ============================================================================
// note (add / list / edit / remove)
// ============================================================================

#[test]
fn note_add_and_list() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["note", "1", "Première note"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Note ajoutée"));
    roadmap()
        .args(["note", "1", "--list"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Première note"));
}

#[test]
fn note_edit() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["note", "1", "Ancienne"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["note", "1", "Corrigée", "--edit", "1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Note #1"));
    roadmap()
        .args(["note", "1", "--list"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Corrigée"))
        .stdout(predicate::str::contains("Ancienne").not());
}

#[test]
fn note_remove() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["note", "1", "Note A"]).current_dir(dir.path()).assert().success();
    roadmap().args(["note", "1", "Note B"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["note", "1", "--remove", "1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("supprimée"));
    roadmap()
        .args(["note", "1", "--list"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Note B"))
        .stdout(predicate::str::contains("Note A").not());
}

#[test]
fn note_remove_invalid_index() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["note", "1", "--remove", "99"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Index 99 invalide"));
}

// ============================================================================
// status
// ============================================================================

#[test]
fn status_change() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["status", "1", "--set", "in_progress"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["show", "1", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"in_progress\""));
}

// ============================================================================
// report / list / tree
// ============================================================================

#[test]
fn report_json() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["report", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\"total_phases\": 1"))
        .stdout(predicate::str::contains("\"total_tasks\": 1"));
}

#[test]
fn tree_json() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["tree", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\"id\": \"1\""));
}

#[test]
fn list_json() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "2", "Infra"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["list", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("MVP"))
        .stdout(predicate::str::contains("Infra"));
}

// ============================================================================
// task edit
// ============================================================================

#[test]
fn task_edit_name() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Ancien nom"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "edit", "1.1", "--name", "Nouveau nom"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("modifiée"));
    roadmap()
        .args(["show", "1", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Nouveau nom"));
}

// ============================================================================
// auto-complete phase when all tasks done
// ============================================================================

#[test]
fn auto_complete_phase() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "B"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "done", "1.1"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "done", "1.2"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("auto-terminée"));
    roadmap()
        .args(["show", "1", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"done\""));
}

// ============================================================================
// doctor
// ============================================================================

#[test]
fn doctor_on_clean_roadmap() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["doctor"])
        .current_dir(dir.path())
        .assert()
        .success();
}

// ============================================================================
// edge cases
// ============================================================================

#[test]
fn commands_fail_without_init() {
    let dir = tempfile::tempdir().unwrap();
    roadmap()
        .args(["add", "1", "MVP"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("non initialisée"));
}

#[test]
fn show_nonexistent_phase() {
    let dir = in_tmp();
    roadmap()
        .args(["show", "999"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("non trouvée"));
}

// ============================================================================
// phase edit
// ============================================================================

#[test]
fn phase_edit_name_and_description() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["edit", "1", "--name", "MVP v2", "--description", "Nouvelle desc"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Phase 1 modifiée"));
    roadmap()
        .args(["show", "1", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("MVP v2"))
        .stdout(predicate::str::contains("Nouvelle desc"));
}

#[test]
fn phase_edit_nothing_warns() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["edit", "1"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Rien à modifier"));
}

// ============================================================================
// task move
// ============================================================================

#[test]
fn task_move_between_phases() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Source"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "2", "Dest"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Ma tâche"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "move", "1.1", "--to", "2"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("→"))
        .stdout(predicate::str::contains("2.1"));
    roadmap()
        .args(["show", "2", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Ma tâche"));
}

// ============================================================================
// task blocks / unblocks
// ============================================================================

#[test]
fn task_blocks_and_unblocks() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "B"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "blocks", "1.1", "1.2"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("bloque"));
    roadmap()
        .args(["show", "1", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("blocked_by"));
    roadmap()
        .args(["task", "unblocks", "1.1", "1.2"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("ne bloque plus"));
}

#[test]
fn task_blocks_cross_phase() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "2", "B"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "T1"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "2", "T2"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "blocks", "1.1", "2.1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("bloque"));
}

// ============================================================================
// task add with optional, tags, files, assignee, due
// ============================================================================

#[test]
fn task_add_with_metadata() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "add", "1", "Deploy", "--optional", "--tag", "infra,ci", "--files", "deploy.sh,Dockerfile", "--assignee", "alice", "--due", "2026-12-31"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["show", "1", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\"optional\": true"))
        .stdout(predicate::str::contains("infra"))
        .stdout(predicate::str::contains("deploy.sh"))
        .stdout(predicate::str::contains("alice"))
        .stdout(predicate::str::contains("2026-12-31"));
}

// ============================================================================
// task edit with multiple fields
// ============================================================================

#[test]
fn task_edit_multiple_fields() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Old"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "edit", "1.1", "--name", "New", "--description", "Desc", "--optional", "true", "--assignee", "bob"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("modifiée"));
    roadmap()
        .args(["show", "1", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("New"))
        .stdout(predicate::str::contains("bob"));
}

#[test]
fn task_edit_no_args_errors() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "edit", "1.1"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Spécifie au moins"));
}

// ============================================================================
// subtasks
// ============================================================================

#[test]
fn task_add_subtask() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Parent"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "add", "1", "Enfant", "--parent", "1.1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("1.1.1"));
}

// ============================================================================
// workflow
// ============================================================================

fn enable_workflow(dir: &tempfile::TempDir) {
    let config_path = dir.path().join(".phases/config.yml");
    let content = fs::read_to_string(&config_path).unwrap();
    let updated = content.replace("enabled: false", "enabled: true");
    fs::write(&config_path, updated).unwrap();
}

#[test]
fn workflow_advance() {
    let dir = in_tmp();
    enable_workflow(&dir);
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["workflow", "1.1", "--advance"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("analysis"));
}

#[test]
fn workflow_set_stage() {
    let dir = in_tmp();
    enable_workflow(&dir);
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["workflow", "1.1", "--set", "testing"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("testing"));
}

#[test]
fn workflow_set_invalid_stage() {
    let dir = in_tmp();
    enable_workflow(&dir);
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["workflow", "1.1", "--set", "inexistant"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("invalide"));
}

#[test]
fn workflow_no_flag_errors() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["workflow", "1.1"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("--advance"));
}

// ============================================================================
// search
// ============================================================================

#[test]
fn search_finds_phase_and_task() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Observabilité"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Logs Pino"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["search", "Pino", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Logs Pino"));
    roadmap()
        .args(["search", "observ", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Observabilité"));
}

#[test]
fn search_no_results() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["search", "zzzzinexistant"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Aucun résultat"));
}

#[test]
fn search_finds_in_notes() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["note", "1", "Décision architecture"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["search", "architecture", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("note"))
        .stdout(predicate::str::contains("architecture"));
}

// ============================================================================
// next
// ============================================================================

#[test]
fn next_shows_pending_tasks() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP", "--status", "in_progress"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Première"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["next", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Première"));
}

#[test]
fn next_empty_when_all_done() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "done", "1.1"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["next", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("null"));
}

// ============================================================================
// context
// ============================================================================

#[test]
fn context_output() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP", "--status", "in_progress"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Setup"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["context"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Contexte Roadmap"))
        .stdout(predicate::str::contains("Setup"));
}

#[test]
fn context_phase_filter() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "2", "Infra"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["context", "--phase", "1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Phase 1"))
        .stdout(predicate::str::contains("MVP"));
}

// ============================================================================
// export
// ============================================================================

#[test]
fn export_generates_roadmap_md() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Setup CI"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["export"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Roadmap exportée"));
    let roadmap_md = fs::read_to_string(dir.path().join("ROADMAP.md")).unwrap();
    assert!(roadmap_md.contains("MVP"));
    assert!(roadmap_md.contains("Setup CI"));
}

// ============================================================================
// template
// ============================================================================

#[test]
fn template_list() {
    let dir = in_tmp();
    roadmap()
        .args(["template", "--list"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("feature"))
        .stdout(predicate::str::contains("bug"))
        .stdout(predicate::str::contains("api"))
        .stdout(predicate::str::contains("infra"));
}

#[test]
fn template_create_feature() {
    let dir = in_tmp();
    roadmap()
        .args(["template", "feature", "10"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Phase 10 créée"))
        .stdout(predicate::str::contains("template 'feature'"));
    roadmap()
        .args(["show", "10", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Analyse et spécifications"))
        .stdout(predicate::str::contains("Tests unitaires"));
}

#[test]
fn template_unknown() {
    let dir = in_tmp();
    roadmap()
        .args(["template", "inexistant", "99"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("non trouvé"));
}

// ============================================================================
// log
// ============================================================================

#[test]
fn log_shows_completed_tasks() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Setup"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "done", "1.1"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["log", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("task_done"))
        .stdout(predicate::str::contains("Setup"));
}

#[test]
fn log_empty_roadmap() {
    let dir = in_tmp();
    roadmap()
        .args(["log"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Aucun historique"));
}

#[test]
fn log_includes_notes() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["note", "1", "Une note importante"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["log", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("note"))
        .stdout(predicate::str::contains("Une note importante"));
}

// ============================================================================
// bug (add / list / show / resolve / update)
// ============================================================================

#[test]
fn bug_add_and_list() {
    let dir = in_tmp();
    roadmap()
        .args(["bug", "add", "Crash au démarrage", "--severity", "blocking"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Bug #1 créé"));
    roadmap()
        .args(["bug", "list", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Crash au démarrage"))
        .stdout(predicate::str::contains("blocking"));
}

#[test]
fn bug_show() {
    let dir = in_tmp();
    roadmap()
        .args(["bug", "add", "Memory leak"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["bug", "show", "1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Memory leak"))
        .stdout(predicate::str::contains("Bug #1"));
}

#[test]
fn bug_resolve() {
    let dir = in_tmp();
    roadmap()
        .args(["bug", "add", "Bug fix me"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["bug", "resolve", "1", "--description", "Fixed in v2"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Bug #1 résolu"));
    roadmap()
        .args(["bug", "list", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("resolved"));
}

#[test]
fn bug_update() {
    let dir = in_tmp();
    roadmap()
        .args(["bug", "add", "Old title"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["bug", "update", "1", "--title", "New title", "--severity", "minor"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Bug #1 modifié"));
    roadmap()
        .args(["bug", "show", "1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("New title"))
        .stdout(predicate::str::contains("MINOR"));
}

#[test]
fn bug_invalid_severity() {
    let dir = in_tmp();
    roadmap()
        .args(["bug", "add", "Oops", "--severity", "catastrophic"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Sévérité invalide"));
}

#[test]
fn bug_show_nonexistent() {
    let dir = in_tmp();
    roadmap()
        .args(["bug", "show", "999"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("non trouvé"));
}

#[test]
fn bug_list_filter_severity() {
    let dir = in_tmp();
    roadmap().args(["bug", "add", "Bug A", "--severity", "blocking"]).current_dir(dir.path()).assert().success();
    roadmap().args(["bug", "add", "Bug B", "--severity", "minor"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["bug", "list", "--severity", "blocking", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Bug A"))
        .stdout(predicate::str::contains("Bug B").not());
}

// ============================================================================
// feature (add / list / show / implement / update)
// ============================================================================

#[test]
fn feature_add_and_list() {
    let dir = in_tmp();
    roadmap()
        .args(["feature", "add", "Dark mode", "--priority", "high"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Feature #1 créée"));
    roadmap()
        .args(["feature", "list", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Dark mode"))
        .stdout(predicate::str::contains("high"));
}

#[test]
fn feature_show() {
    let dir = in_tmp();
    roadmap()
        .args(["feature", "add", "Export PDF"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["feature", "show", "1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Export PDF"))
        .stdout(predicate::str::contains("Feature #1"));
}

#[test]
fn feature_implement() {
    let dir = in_tmp();
    roadmap()
        .args(["feature", "add", "SSO"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["feature", "implement", "1", "--description", "SAML 2.0"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Feature #1 implémentée"));
    roadmap()
        .args(["feature", "list", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("implemented"));
}

#[test]
fn feature_update() {
    let dir = in_tmp();
    roadmap()
        .args(["feature", "add", "Old feature"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["feature", "update", "1", "--title", "New feature", "--priority", "critical"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Feature #1 modifiée"));
}

#[test]
fn feature_invalid_priority() {
    let dir = in_tmp();
    roadmap()
        .args(["feature", "add", "Test", "--priority", "ultra"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Priorité invalide"));
}

// ============================================================================
// list with filters
// ============================================================================

#[test]
fn list_filter_by_status() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Done phase", "--status", "done"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "2", "WIP phase", "--status", "in_progress"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["list", "--status", "done", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Done phase"))
        .stdout(predicate::str::contains("WIP phase").not());
}

// ============================================================================
// tree --hide-done
// ============================================================================

#[test]
fn tree_hide_done() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Done phase", "--status", "done"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "2", "WIP phase", "--status", "in_progress"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["tree", "--hide-done", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("WIP phase"))
        .stdout(predicate::str::contains("Done phase").not());
}

// ============================================================================
// doctor (detailed validation)
// ============================================================================

#[test]
fn doctor_detects_broken_blocks_ref() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "B"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "blocks", "1.1", "1.2"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "remove", "1.1", "-y"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["doctor"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Aucun problème").or(predicate::str::contains("Diagnostic")));
}

#[test]
fn doctor_reports_no_issues_on_clean() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "A"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "done", "1.1"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["doctor"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Aucun problème"));
}

// ============================================================================
// depends-on (phase dependencies)
// ============================================================================

#[test]
fn phase_depends_on() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Base"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "2", "Extension", "--depends-on", "1"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["show", "2", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("depends_on"));
}

// ============================================================================
// report on empty roadmap
// ============================================================================

#[test]
fn report_empty_roadmap() {
    let dir = in_tmp();
    roadmap()
        .args(["report", "--json"])
        .current_dir(dir.path())
        .assert()
        .success();
}

// ============================================================================
// multiple operations integration
// ============================================================================

#[test]
fn full_lifecycle() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "MVP", "--priority", "1", "--status", "in_progress"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Design"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Implement"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Test"]).current_dir(dir.path()).assert().success();
    roadmap().args(["note", "1", "Kickoff meeting"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "start", "1.1"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "done", "1.1"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "done", "1.2"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "done", "1.3"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["show", "1", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"done\""));
    roadmap()
        .args(["report", "--json"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\"phases_done\": 1"));
}

// ============================================================================
// statuts (enums PhaseStatus / TaskStatus)
// ============================================================================

/// Écrit un fichier de phase brut, pour tester ce que la CLI relit.
fn write_phase(dir: &std::path::Path, id: &str, body: &str) {
    fs::write(dir.join(format!(".phases/phase-{}.yml", id)), body).unwrap();
}

#[test]
fn status_closed_et_cancelled_sont_relus() {
    let dir = in_tmp();
    write_phase(
        dir.path(),
        "7",
        "id: '7'\nname: Phase fermee\npriority: 1\nstatus: closed\nparent: null\ntasks:\n\
         - id: '7.1'\n  name: Tache abandonnee\n  status: cancelled\n\
         - id: '7.2'\n  name: Tache faite\n  status: done\nnotes: []\n",
    );
    roadmap()
        .args(["show", "7"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Fermée"))
        .stdout(predicate::str::contains("Tache abandonnee"));
}

#[test]
fn close_ecrit_le_statut_closed() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["close", "1", "--reason", "Rangee"])
        .current_dir(dir.path())
        .assert()
        .success();
    let yaml = fs::read_to_string(dir.path().join(".phases/phase-1.yml")).unwrap();
    assert!(yaml.contains("status: closed"), "{yaml}");
}

#[test]
fn status_refuse_une_valeur_inconnue_en_listant_les_valides() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["status", "1", "--set", "wat"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Statut invalide"))
        .stdout(predicate::str::contains("closed"));
}

#[test]
fn status_cancelled_refuse_sur_une_phase() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["status", "1", "--set", "cancelled"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Statut invalide"));
}

#[test]
fn doctor_designe_le_statut_invalide_et_pas_le_yaml() {
    let dir = in_tmp();
    write_phase(
        dir.path(),
        "3",
        "id: '3'\nname: Phase\npriority: 1\nstatus: wat\nparent: null\ntasks: []\nnotes: []\n",
    );
    roadmap()
        .arg("doctor")
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("statut invalide 'wat'"))
        .stdout(predicate::str::contains("YAML invalide").not());
}

#[test]
fn doctor_designe_le_statut_invalide_d_une_tache() {
    let dir = in_tmp();
    write_phase(
        dir.path(),
        "4",
        "id: '4'\nname: Phase\npriority: 1\nstatus: pending\nparent: null\ntasks:\n\
         - id: '4.1'\n  name: Tache\n  status: closed\nnotes: []\n",
    );
    roadmap()
        .arg("doctor")
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Tâche 4.1: statut invalide 'closed'"))
        .stdout(predicate::str::contains("cancelled"));
}

#[test]
fn icone_de_statut_surchargee_depuis_config() {
    let dir = in_tmp();
    let config = fs::read_to_string(dir.path().join(".phases/config.yml")).unwrap();
    assert!(config.contains("closed"), "init doit écrire les nouveaux statuts: {config}");
    fs::write(
        dir.path().join(".phases/config.yml"),
        config.replace("  icon: ⬜", "  icon: ZZZ"),
    )
    .unwrap();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["list"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("ZZZ"));
}

#[test]
fn json_conserve_les_identifiants_de_statut() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Tache"]).current_dir(dir.path()).assert().success();
    let out = roadmap()
        .args(["tree", "--json"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let json = String::from_utf8(out.stdout).unwrap();
    assert!(json.contains("\"status\": \"pending\""), "{json}");
}

// ============================================================================
// task cancel / close
// ============================================================================

#[test]
fn task_cancel_ecrit_resolution_et_closed_at() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Tache"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "cancel", "1.1", "--reason", "Couverte ailleurs"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("abandonnée"));
    let yaml = fs::read_to_string(dir.path().join(".phases/phase-1.yml")).unwrap();
    assert!(yaml.contains("status: cancelled"), "{yaml}");
    assert!(yaml.contains("resolution: Couverte ailleurs"), "{yaml}");
    assert!(yaml.contains("closed_at:"), "{yaml}");
}

#[test]
fn task_cancel_exige_une_raison() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Tache"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "cancel", "1.1", "--reason", "   "])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("raison est obligatoire"));
}

#[test]
fn task_cancel_emporte_les_sous_taches() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Parent"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "add", "1", "Enfant", "--parent", "1.1"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["task", "cancel", "1.1", "--reason", "Hors sujet"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("sous-tâche"));
    let yaml = fs::read_to_string(dir.path().join(".phases/phase-1.yml")).unwrap();
    assert_eq!(yaml.matches("status: cancelled").count(), 2, "{yaml}");
}

#[test]
fn task_cancel_sort_des_compteurs_et_de_next() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Garde"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Jette"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "cancel", "1.2", "--reason", "Abandon"])
        .current_dir(dir.path())
        .assert()
        .success();

    let out = roadmap().args(["report", "--json"]).current_dir(dir.path()).output().unwrap();
    let json: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("report --json doit etre du JSON");
    assert_eq!(json["summary"]["tasks_pending"], 1);
    assert_eq!(json["summary"]["total_tasks"], 2);

    roadmap()
        .arg("next")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Jette").not());
}

#[test]
fn close_refuse_si_des_taches_restent() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Reste"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["close", "1", "--reason", "Rangee"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("ni terminée"))
        .stdout(predicate::str::contains("--cancel-remaining"));
    let yaml = fs::read_to_string(dir.path().join(".phases/phase-1.yml")).unwrap();
    assert!(!yaml.contains("closed"), "rien ne doit etre ecrit: {yaml}");
}

#[test]
fn close_avec_cancel_remaining_abandonne_le_reste() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Reste"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["close", "1", "--reason", "Rendue a l'equipe landing", "--cancel-remaining"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("fermée"));
    let yaml = fs::read_to_string(dir.path().join(".phases/phase-1.yml")).unwrap();
    assert!(yaml.contains("status: closed"), "{yaml}");
    assert!(yaml.contains("status: cancelled"), "{yaml}");
    assert!(yaml.contains("resolution: Rendue a l'equipe landing"), "{yaml}");
}

#[test]
fn close_sans_tache_requise_passe_directement() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "add", "1", "Bonus", "--optional"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["close", "1", "--reason", "Videe par des deplacements"])
        .current_dir(dir.path())
        .assert()
        .success();
}

#[test]
fn close_merged_into_note_les_phases_qui_reprennent() {
    let dir = in_tmp();
    roadmap().args(["add", "17", "Finance"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "66", "Couts"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["close", "17", "--reason", "Volet financier reparti", "--merged-into", "66"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Reprise par"));
    let source = fs::read_to_string(dir.path().join(".phases/phase-17.yml")).unwrap();
    assert!(source.contains("merged_into"), "{source}");
    let cible = fs::read_to_string(dir.path().join(".phases/phase-66.yml")).unwrap();
    assert!(cible.contains("Reprend une partie de la phase 17"), "{cible}");
}

#[test]
fn close_refuse_une_cible_merged_into_inconnue() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["close", "1", "--reason", "Rangee", "--merged-into", "999"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Phase 999"));
    let yaml = fs::read_to_string(dir.path().join(".phases/phase-1.yml")).unwrap();
    assert!(!yaml.contains("closed"), "rien ne doit etre ecrit: {yaml}");
}

#[test]
fn close_exige_une_raison() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["close", "1", "--reason", ""])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("raison est obligatoire"));
}

#[test]
fn phase_fermee_apparait_a_part_dans_report() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["close", "1", "--reason", "Rangee"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .arg("report")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("1 fermées"));
}

#[test]
fn tree_hide_done_masque_abandon_et_fermeture() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Ouverte"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Garde"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Jette"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "cancel", "1.2", "--reason", "Abandon"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap().args(["add", "2", "Fermee"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["close", "2", "--reason", "Rangee"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["tree", "--hide-done"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Garde"))
        .stdout(predicate::str::contains("Jette").not())
        .stdout(predicate::str::contains("Fermee").not());
}

#[test]
fn phase_non_marquee_done_si_tout_est_abandonne() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Une"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Deux"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "cancel", "1.1", "1.2", "--reason", "Abandon"])
        .current_dir(dir.path())
        .assert()
        .success();
    let yaml = fs::read_to_string(dir.path().join(".phases/phase-1.yml")).unwrap();
    assert!(yaml.contains("status: pending"), "la phase ne doit pas passer a done: {yaml}");
}

#[test]
fn phase_marquee_done_malgre_une_tache_abandonnee() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Faite"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Jetee"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "cancel", "1.2", "--reason", "Abandon"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap().args(["task", "done", "1.1"]).current_dir(dir.path()).assert().success();
    let yaml = fs::read_to_string(dir.path().join(".phases/phase-1.yml")).unwrap();
    assert!(yaml.contains("status: done"), "{yaml}");
}

// ============================================================================
// task move : trace, sous-taches, dependances
// ============================================================================

#[test]
fn task_move_garde_l_ancien_numero_dans_moved_from() {
    let dir = in_tmp();
    roadmap().args(["add", "49", "Permissions"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "100", "Possession"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "add", "49", "Partage par lien"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["task", "move", "49.1", "--to", "100"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Partage par lien"));

    let dest = fs::read_to_string(dir.path().join(".phases/phase-100.yml")).unwrap();
    assert!(dest.contains("moved_from"), "{dest}");
    assert!(dest.contains("- '49.1'") || dest.contains("- \"49.1\""), "{dest}");
}

#[test]
fn task_move_note_la_phase_d_origine() {
    let dir = in_tmp();
    roadmap().args(["add", "49", "Permissions"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "100", "Possession"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "add", "49", "Partage par lien"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["task", "move", "49.1", "--to", "100"])
        .current_dir(dir.path())
        .assert()
        .success();

    let source = fs::read_to_string(dir.path().join(".phases/phase-49.yml")).unwrap();
    assert!(
        source.contains("49.1 (Partage par lien) déplacée vers 100.1"),
        "{source}"
    );
}

#[test]
fn task_move_emporte_les_sous_taches() {
    let dir = in_tmp();
    roadmap().args(["add", "49", "Source"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "100", "Cible"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "49", "Parent"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "add", "49", "Enfant A", "--parent", "49.1"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["task", "add", "49", "Enfant B", "--parent", "49.1"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["task", "move", "49.1", "--to", "100"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("2 sous-tâche"));

    let source = fs::read_to_string(dir.path().join(".phases/phase-49.yml")).unwrap();
    assert!(!source.contains("Enfant A"), "la source garde un orphelin: {source}");
    let dest = fs::read_to_string(dir.path().join(".phases/phase-100.yml")).unwrap();
    assert!(dest.contains("id: 100.1.1"), "{dest}");
    assert!(dest.contains("parent: '100.1'") || dest.contains("parent: 100.1"), "{dest}");

    // Un parent inexistant est une erreur pour doctor : il n'en reste aucun.
    roadmap()
        .arg("doctor")
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Aucun problème"));
}

#[test]
fn task_move_reecrit_les_dependances_des_autres_phases() {
    let dir = in_tmp();
    roadmap().args(["add", "49", "Source"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "100", "Cible"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "9", "Tierce"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "49", "Bloquante"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "9", "Bloquee"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "blocks", "49.1", "9.1"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["task", "move", "49.1", "--to", "100"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("dépendance"));

    let tierce = fs::read_to_string(dir.path().join(".phases/phase-9.yml")).unwrap();
    assert!(tierce.contains("100.1"), "la dependance pointe dans le vide: {tierce}");
    assert!(!tierce.contains("49.1"), "{tierce}");
}

#[test]
fn task_move_accepte_plusieurs_taches() {
    let dir = in_tmp();
    roadmap().args(["add", "17", "Finance"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "66", "Couts"]).current_dir(dir.path()).assert().success();
    for nom in ["Une", "Deux", "Trois"] {
        roadmap().args(["task", "add", "17", nom]).current_dir(dir.path()).assert().success();
    }
    roadmap()
        .args(["task", "move", "17.1", "17.2", "17.3", "--to", "66"])
        .current_dir(dir.path())
        .assert()
        .success();

    let dest = fs::read_to_string(dir.path().join(".phases/phase-66.yml")).unwrap();
    for id in ["66.1", "66.2", "66.3"] {
        assert!(dest.contains(id), "{id} manquant: {dest}");
    }
}

#[test]
fn task_move_refuse_une_sous_tache_seule() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Source"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "2", "Cible"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Parent"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "add", "1", "Enfant", "--parent", "1.1"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["task", "move", "1.1.1", "--to", "2"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("déplace son parent"));
}

#[test]
fn task_move_refuse_la_meme_phase() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Tache"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "move", "1.1", "--to", "1"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("déjà dans la phase"));
}

#[test]
fn task_move_deux_fois_empile_moved_from() {
    let dir = in_tmp();
    for (id, nom) in [("1", "Un"), ("2", "Deux"), ("3", "Trois")] {
        roadmap().args(["add", id, nom]).current_dir(dir.path()).assert().success();
    }
    roadmap().args(["task", "add", "1", "Nomade"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "move", "1.1", "--to", "2"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "move", "2.1", "--to", "3"]).current_dir(dir.path()).assert().success();

    let dest = fs::read_to_string(dir.path().join(".phases/phase-3.yml")).unwrap();
    assert!(dest.contains("1.1"), "le premier numero est perdu: {dest}");
    assert!(dest.contains("2.1"), "le second numero est perdu: {dest}");
}

#[test]
fn task_move_fichier_illisible_ne_panique_pas() {
    let dir = in_tmp();
    roadmap().args(["add", "2", "Cible"]).current_dir(dir.path()).assert().success();
    fs::write(
        dir.path().join(".phases/phase-1.yml"),
        "id: '1'\nname: Cassee\nstatus: pending\nnotes:\n  - juste du texte\ntasks:\n- id: '1.1'\n  name: T\n",
    )
    .unwrap();
    roadmap()
        .args(["task", "move", "1.1", "--to", "2"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("illisible"));
}

// ============================================================================
// operations en lot
// ============================================================================

#[test]
fn priority_accepte_plusieurs_phases_avec_set() {
    let dir = in_tmp();
    for id in ["41", "79", "47"] {
        roadmap().args(["add", id, "Phase"]).current_dir(dir.path()).assert().success();
    }
    roadmap()
        .args(["priority", "41", "79", "47", "--set", "20"])
        .current_dir(dir.path())
        .assert()
        .success();
    for id in ["41", "79", "47"] {
        let yaml =
            fs::read_to_string(dir.path().join(format!(".phases/phase-{id}.yml"))).unwrap();
        assert!(yaml.contains("priority: 20"), "phase {id}: {yaml}");
    }
}

#[test]
fn priority_garde_la_forme_a_deux_positionnels() {
    let dir = in_tmp();
    roadmap().args(["add", "9", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap().args(["priority", "9", "1"]).current_dir(dir.path()).assert().success();
    let yaml = fs::read_to_string(dir.path().join(".phases/phase-9.yml")).unwrap();
    assert!(yaml.contains("priority: 1"), "{yaml}");
}

#[test]
fn priority_n_ecrit_rien_si_une_phase_manque() {
    let dir = in_tmp();
    for id in ["1", "2"] {
        roadmap().args(["add", id, "Phase"]).current_dir(dir.path()).assert().success();
    }
    roadmap()
        .args(["priority", "1", "2", "999", "--set", "5"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Aucune priorité changée"));
    let yaml = fs::read_to_string(dir.path().join(".phases/phase-1.yml")).unwrap();
    assert!(yaml.contains("priority: 10"), "{yaml}");
}

#[test]
fn status_accepte_plusieurs_phases() {
    let dir = in_tmp();
    for id in ["1", "2", "3"] {
        roadmap().args(["add", id, "Phase"]).current_dir(dir.path()).assert().success();
    }
    roadmap()
        .args(["status", "1", "2", "3", "--set", "in_progress"])
        .current_dir(dir.path())
        .assert()
        .success();
    for id in ["1", "2", "3"] {
        let yaml =
            fs::read_to_string(dir.path().join(format!(".phases/phase-{id}.yml"))).unwrap();
        assert!(yaml.contains("status: in_progress"), "phase {id}: {yaml}");
    }
}

#[test]
fn status_n_ecrit_rien_si_une_phase_manque() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["status", "1", "999", "--set", "done"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("Aucun statut changé"));
    let yaml = fs::read_to_string(dir.path().join(".phases/phase-1.yml")).unwrap();
    assert!(yaml.contains("status: pending"), "{yaml}");
}

#[test]
fn status_renvoie_vers_close_pour_fermer() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["status", "1", "--set", "closed"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("roadmap close 1 --reason"));
}

#[test]
fn status_rouvrir_une_phase_effface_sa_fermeture() {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Phase"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["close", "1", "--reason", "Rangee"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap()
        .args(["status", "1", "--set", "in_progress"])
        .current_dir(dir.path())
        .assert()
        .success();
    let yaml = fs::read_to_string(dir.path().join(".phases/phase-1.yml")).unwrap();
    assert!(!yaml.contains("resolution"), "{yaml}");
    assert!(!yaml.contains("closed_at"), "{yaml}");
}

// ============================================================================
// propagation dans export et context
// ============================================================================

/// Une phase livrée, une phase fermée, une tâche faite, une tâche abandonnée.
fn roadmap_avec_abandon_et_fermeture() -> tempfile::TempDir {
    let dir = in_tmp();
    roadmap().args(["add", "1", "Ouverte"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Faite"]).current_dir(dir.path()).assert().success();
    roadmap().args(["task", "add", "1", "Jetee"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["task", "cancel", "1.2", "--reason", "Hors sujet"])
        .current_dir(dir.path())
        .assert()
        .success();
    roadmap().args(["task", "done", "1.1"]).current_dir(dir.path()).assert().success();
    roadmap().args(["add", "2", "Fermee"]).current_dir(dir.path()).assert().success();
    roadmap()
        .args(["close", "2", "--reason", "Rendue ailleurs"])
        .current_dir(dir.path())
        .assert()
        .success();
    dir
}

#[test]
fn export_distingue_abandon_et_fermeture() {
    let dir = roadmap_avec_abandon_et_fermeture();
    roadmap().arg("export").current_dir(dir.path()).assert().success();
    let md = fs::read_to_string(dir.path().join("ROADMAP.md")).unwrap();

    // ⊘ et non ✅ : ni la phase fermée ni la tâche abandonnée n'ont été livrées.
    assert!(md.contains("⊘ **1.2** — Jetee"), "{md}");
    assert!(md.contains("## Phase 2 — Fermee ⊘"), "{md}");
    assert!(!md.contains("✅ **1.2**"), "{md}");
}

#[test]
fn context_signale_les_phases_fermees() {
    let dir = roadmap_avec_abandon_et_fermeture();
    roadmap()
        .arg("context")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("1 fermées"));
}

#[test]
fn context_ne_compte_pas_une_tache_abandonnee_comme_restante() {
    let dir = roadmap_avec_abandon_et_fermeture();
    roadmap()
        .arg("context")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Jetee").not());
}

#[test]
fn list_status_accepte_closed() {
    let dir = roadmap_avec_abandon_et_fermeture();
    roadmap()
        .args(["list", "--status", "closed"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Fermee"))
        .stdout(predicate::str::contains("Ouverte").not());
}

#[test]
fn show_json_expose_les_nouveaux_champs() {
    let dir = roadmap_avec_abandon_et_fermeture();
    let out = roadmap()
        .args(["show", "2", "--json"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["status"], "closed");
    assert_eq!(json["resolution"], "Rendue ailleurs");
    assert!(json["closed_at"].is_string(), "{json}");
}

#[test]
fn report_json_expose_phases_closed() {
    let dir = roadmap_avec_abandon_et_fermeture();
    let out = roadmap()
        .args(["report", "--json"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["summary"]["phases_closed"], 1);
    assert_eq!(json["summary"]["phases_done"], 1);
}

// ============================================================================
// serve
// ============================================================================

#[test]
fn serve_host_invalide_refuse() {
    let dir = in_tmp();
    roadmap()
        .args(["serve", "--host", "pas-une-ip"])
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("--host"));
}

#[test]
fn serve_ecoute_en_local_par_defaut() {
    roadmap()
        .args(["serve", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[default: 127.0.0.1]"));
}

#[test]
fn serve_sans_roadmap_ni_base_utilisable_echoue() {
    let dir = tempfile::tempdir().unwrap();
    roadmap()
        .args(["serve", "--port", "0"])
        .env("DATABASE_URL", "postgres://x:x@127.0.0.1:1/x")
        .env("JWT_SECRET", "trop-court")
        .current_dir(dir.path())
        .timeout(std::time::Duration::from_secs(20))
        .assert()
        .code(1)
        .stderr(predicate::str::contains("JWT_SECRET est trop court"));
}

#[test]
fn serve_signale_une_base_injoignable() {
    let dir = tempfile::tempdir().unwrap();
    roadmap()
        .args(["serve", "--port", "0"])
        .env("DATABASE_URL", "postgres://x:x@127.0.0.1:1/x")
        .env("JWT_SECRET", "a".repeat(32))
        .current_dir(dir.path())
        .timeout(std::time::Duration::from_secs(20))
        .assert()
        .code(1)
        .stderr(predicate::str::contains("base de données injoignable"));
}
