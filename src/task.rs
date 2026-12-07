use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};

/// Une tâche à faire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    #[serde(default)]
    pub done: bool,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub completed_at: Option<DateTime<Utc>>,
}

impl Task {
    /// Crée une tâche non terminée, datée de maintenant.
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            done: false,
            created_at: Utc::now(),
            completed_at: None,
        }
    }

    /// Marque la tâche comme terminée. Renvoie `false` si elle l'était déjà.
    pub fn complete(&mut self) -> bool {
        if self.done {
            return false;
        }
        self.done = true;
        self.completed_at = Some(Utc::now());
        true
    }

    /// Rouvre une tâche terminée. Renvoie `false` si elle était déjà ouverte.
    pub fn reopen(&mut self) -> bool {
        if !self.done {
            return false;
        }
        self.done = false;
        self.completed_at = None;
        true
    }

    /// Date de création formatée dans le fuseau horaire local.
    pub fn created_local(&self) -> String {
        self.created_at
            .with_timezone(&Local)
            .format("%d/%m/%Y à %H:%M")
            .to_string()
    }

    /// Date de fin formatée dans le fuseau horaire local, si la tâche est terminée.
    pub fn completed_local(&self) -> Option<String> {
        self.completed_at.map(|date| {
            date.with_timezone(&Local)
                .format("%d/%m/%Y à %H:%M")
                .to_string()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_task_is_pending() {
        let task = Task::new(1, "Écrire des tests");

        assert_eq!(task.id, 1);
        assert_eq!(task.title, "Écrire des tests");
        assert!(!task.done);
        assert!(task.completed_at.is_none());
        assert!(task.completed_local().is_none());
    }

    #[test]
    fn complete_then_reopen() {
        let mut task = Task::new(7, "Faire le ménage");

        assert!(task.complete());
        assert!(task.done);
        assert!(task.completed_at.is_some());
        assert!(task.completed_local().is_some());

        // Deuxième complétion : aucun changement.
        assert!(!task.complete());

        assert!(task.reopen());
        assert!(!task.done);
        assert!(task.completed_at.is_none());

        // Deuxième réouverture : aucun changement.
        assert!(!task.reopen());
    }
}
