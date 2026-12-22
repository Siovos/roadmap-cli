use askama::Template;
use crate::phase::{Phase, Task};
use crate::status::{PhaseStatus, TaskStatus};

/// Phase info for display in templates
pub struct PhaseInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub priority: u32,
    pub status: PhaseStatus,
    /// Icône résolue côté Rust : les templates ne décident plus des statuts.
    pub status_icon: String,
    pub status_label: String,
    pub status_class: &'static str,
    pub tasks_done: usize,
    pub tasks_total: usize,
}

impl From<&Phase> for PhaseInfo {
    fn from(phase: &Phase) -> Self {
        let tasks_done = phase.tasks.iter().filter(|t| t.status == TaskStatus::Done).count();
        let tasks_total = phase.tasks.len();

        PhaseInfo {
            id: phase.id.clone(),
            name: phase.name.clone(),
            description: phase.description.clone(),
            priority: phase.priority,
            status: phase.status,
            status_icon: phase.status.icon(),
            status_label: phase.status.label(),
            status_class: phase.status.css_class(),
            tasks_done,
            tasks_total,
        }
    }
}

/// Task info for display in templates
pub struct TaskInfo {
    pub id: String,
    pub name: String,
    pub status: TaskStatus,
    pub status_icon: String,
    pub status_label: String,
    pub status_class: &'static str,
    pub optional: bool,
    pub workflow_stage: Option<String>,
}

impl From<&Task> for TaskInfo {
    fn from(task: &Task) -> Self {
        TaskInfo {
            id: task.id.clone(),
            name: task.name.clone(),
            status: task.status,
            status_icon: task.status.icon(),
            status_label: task.status.label(),
            status_class: task.status.css_class(),
            optional: task.optional,
            workflow_stage: task.workflow_stage.clone(),
        }
    }
}

/// Kanban index page
#[derive(Template)]
#[template(path = "index.html")]
pub struct IndexTemplate {
    pub title: String,
    pub current_page: String,
    pub phases_pending: Vec<PhaseInfo>,
    pub phases_in_progress: Vec<PhaseInfo>,
    pub phases_done: Vec<PhaseInfo>,
    pub phases_blocked: Vec<PhaseInfo>,
    pub phases_closed: Vec<PhaseInfo>,
}

/// Phases list page
#[derive(Template)]
#[template(path = "phases.html")]
pub struct PhasesTemplate {
    pub title: String,
    pub current_page: String,
    pub phases: Vec<PhaseInfo>,
}

/// Single phase detail page
#[derive(Template)]
#[template(path = "phase.html")]
pub struct PhaseTemplate {
    pub title: String,
    pub current_page: String,
    pub phase: PhaseInfo,
    pub tasks: Vec<TaskInfo>,
    pub notes: Vec<NoteInfo>,
}

pub struct NoteInfo {
    pub date: String,
    pub content: String,
}

/// Error page (404, etc.)
#[derive(Template)]
#[template(path = "error.html")]
pub struct ErrorTemplate {
    pub title: String,
    pub current_page: String,
    pub error_code: u16,
    pub error_message: String,
}
