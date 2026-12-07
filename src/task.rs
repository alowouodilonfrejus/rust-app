use std::cmp::Ordering;

use chrono::{DateTime, Local, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

/// Priorité d'une tâche, de la plus basse à la plus haute.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    Serialize,
    Deserialize,
    clap::ValueEnum,
)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
}

impl Priority {
    /// Libellé français affiché dans la liste.
    pub fn label(self) -> &'static str {
        match self {
            Priority::Low => "basse",
            Priority::Normal => "normale",
            Priority::High => "haute",
        }
    }
}

/// Ordre de tri des tâches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum SortOrder {
    /// Priorité, puis échéance, puis identifiant.
    #[default]
    Smart,
    /// Identifiant croissant.
    Id,
    /// Priorité décroissante.
    Priority,
    /// Échéance la plus proche d'abord (sans échéance en dernier).
    Due,
}

/// Une tâche à faire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub priority: Priority,
    #[serde(default)]
    pub due: Option<NaiveDate>,
    #[serde(default)]
    pub tags: Vec<String>,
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
            priority: Priority::Normal,
            due: None,
            tags: Vec::new(),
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

    /// Vrai si la tâche n'est pas terminée et que son échéance est passée.
    pub fn is_overdue(&self, today: NaiveDate) -> bool {
        !self.done && self.due.is_some_and(|due| due < today)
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

/// Formate une date au format français `JJ/MM/AAAA`.
pub fn format_date(date: NaiveDate) -> String {
    date.format("%d/%m/%Y").to_string()
}

/// Trie des références de tâches selon l'ordre demandé.
pub fn sort_tasks(tasks: &mut [&Task], order: SortOrder) {
    match order {
        SortOrder::Id => tasks.sort_by_key(|task| task.id),
        SortOrder::Priority => {
            tasks.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)))
        }
        SortOrder::Due => tasks.sort_by(|a, b| compare_due(a, b)),
        SortOrder::Smart => {
            tasks.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| compare_due(a, b)))
        }
    }
}

fn compare_due(a: &Task, b: &Task) -> Ordering {
    match (a.due, b.due) {
        (Some(left), Some(right)) => left.cmp(&right).then_with(|| a.id.cmp(&b.id)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => a.id.cmp(&b.id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: u64, title: &str) -> Task {
        Task::new(id, title)
    }

    fn ids(tasks: &[&Task]) -> Vec<u64> {
        tasks.iter().map(|task| task.id).collect()
    }

    #[test]
    fn new_task_is_pending_with_defaults() {
        let task = Task::new(1, "Écrire des tests");

        assert_eq!(task.id, 1);
        assert_eq!(task.title, "Écrire des tests");
        assert!(!task.done);
        assert_eq!(task.priority, Priority::Normal);
        assert!(task.due.is_none());
        assert!(task.tags.is_empty());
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

    #[test]
    fn priority_order_is_low_normal_high() {
        assert!(Priority::Low < Priority::Normal);
        assert!(Priority::Normal < Priority::High);
    }

    #[test]
    fn overdue_only_for_pending_tasks_with_past_due_date() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        let mut task = task(1, "Payer la facture");

        task.due = Some(NaiveDate::from_ymd_opt(2026, 12, 6).unwrap());
        assert!(task.is_overdue(today));

        task.due = Some(today);
        assert!(!task.is_overdue(today));

        task.due = Some(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
        assert!(!task.is_overdue(today));

        task.due = None;
        assert!(!task.is_overdue(today));

        // Une tâche terminée n'est jamais en retard.
        let mut done = task;
        done.due = Some(NaiveDate::from_ymd_opt(2000, 1, 1).unwrap());
        done.complete();
        assert!(!done.is_overdue(today));
    }

    #[test]
    fn sort_by_id() {
        let (a, b, c) = (task(3, "C"), task(1, "A"), task(2, "B"));
        let mut tasks = vec![&a, &b, &c];

        sort_tasks(&mut tasks, SortOrder::Id);

        assert_eq!(ids(&tasks), vec![1, 2, 3]);
    }

    #[test]
    fn sort_by_priority_then_id() {
        let (mut a, mut b, mut c) = (task(1, "A"), task(2, "B"), task(3, "C"));
        a.priority = Priority::Low;
        b.priority = Priority::High;
        c.priority = Priority::High;
        let mut tasks = vec![&a, &b, &c];

        sort_tasks(&mut tasks, SortOrder::Priority);

        assert_eq!(ids(&tasks), vec![2, 3, 1]);
    }

    #[test]
    fn sort_by_due_puts_missing_dates_last() {
        let (mut a, b, mut c) = (task(1, "A"), task(2, "B"), task(3, "C"));
        c.due = Some(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
        a.due = Some(NaiveDate::from_ymd_opt(2026, 12, 9).unwrap());
        let mut tasks = vec![&b, &a, &c];

        sort_tasks(&mut tasks, SortOrder::Due);

        assert_eq!(ids(&tasks), vec![3, 1, 2]);
    }

    #[test]
    fn smart_sort_combines_priority_and_due() {
        let (mut a, mut b, mut c, mut d) = (task(1, "A"), task(2, "B"), task(3, "C"), task(4, "D"));
        a.priority = Priority::High;
        a.due = Some(NaiveDate::from_ymd_opt(2026, 12, 10).unwrap());
        b.priority = Priority::High;
        b.due = Some(NaiveDate::from_ymd_opt(2026, 12, 5).unwrap());
        c.priority = Priority::Normal;
        c.due = Some(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
        d.priority = Priority::High;
        let mut tasks = vec![&a, &b, &c, &d];

        sort_tasks(&mut tasks, SortOrder::Smart);

        // B (haute, 05/12) < A (haute, 10/12) < D (haute, sans date) < C (normale).
        assert_eq!(ids(&tasks), vec![2, 1, 4, 3]);
    }
}
