use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::task::{Priority, Task};

/// Filtre d'affichage des tâches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    Pending,
    Done,
    All,
}

impl Filter {
    fn matches(self, task: &Task) -> bool {
        match self {
            Filter::All => true,
            Filter::Pending => !task.done,
            Filter::Done => task.done,
        }
    }
}

/// Nouvelle valeur d'échéance lors d'une modification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DueChange {
    #[default]
    Keep,
    Set(NaiveDate),
    Clear,
}

/// Modification partielle d'une tâche.
#[derive(Debug, Default)]
pub struct TaskUpdate {
    pub title: Option<String>,
    pub priority: Option<Priority>,
    pub due: DueChange,
    pub add_tags: Vec<String>,
    pub remove_tags: Vec<String>,
}

impl TaskUpdate {
    /// Vrai si aucune modification n'est demandée.
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.priority.is_none()
            && self.due == DueChange::Keep
            && self.add_tags.is_empty()
            && self.remove_tags.is_empty()
    }
}

/// Collection persistante de tâches, sérialisée en JSON.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    tasks: Vec<Task>,
}

impl Store {
    /// Charge le magasin depuis `path`, ou en crée un vide si le fichier n'existe pas.
    pub fn open(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(contents) if contents.trim().is_empty() => Ok(Self::default()),
            Ok(contents) => {
                let mut store: Self = serde_json::from_str(&contents)
                    .with_context(|| format!("fichier de tâches invalide : {}", path.display()))?;
                store.repair_next_id();
                Ok(store)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => {
                Err(error).with_context(|| format!("impossible de lire {}", path.display()))
            }
        }
    }

    /// Écrit le magasin dans `path` de façon atomique (fichier temporaire + renommage).
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("impossible de créer {}", parent.display()))?;
        }

        let json = serde_json::to_string_pretty(self)
            .context("impossible d'encoder les tâches en JSON")?;
        let tmp = temporary_path(path);
        fs::write(&tmp, json).with_context(|| format!("impossible d'écrire {}", tmp.display()))?;
        fs::rename(&tmp, path)
            .with_context(|| format!("impossible de remplacer {}", path.display()))?;

        Ok(())
    }

    /// Ajoute une tâche et renvoie sa copie.
    pub fn add(
        &mut self,
        title: &str,
        priority: Priority,
        due: Option<NaiveDate>,
        tags: &[String],
    ) -> Result<Task> {
        let title = title.trim();
        if title.is_empty() {
            bail!("le titre d'une tâche ne peut pas être vide");
        }
        let tags = normalize_tags(tags)?;

        let mut task = Task::new(self.next_id.max(1), title);
        task.priority = priority;
        task.due = due;
        task.tags = tags;

        self.next_id = task.id + 1;
        self.tasks.push(task.clone());

        Ok(task)
    }

    /// Applique une modification partielle à une tâche.
    pub fn update(&mut self, id: u64, update: &TaskUpdate) -> Result<Task> {
        if update.is_empty() {
            bail!("aucune modification demandée");
        }

        let added_tags = normalize_tags(&update.add_tags)?;
        let removed_tags = normalize_tags(&update.remove_tags)?;

        let task = self.get_mut(id)?;

        if let Some(title) = &update.title {
            let title = title.trim();
            if title.is_empty() {
                bail!("le titre d'une tâche ne peut pas être vide");
            }
            task.title = title.to_owned();
        }

        if let Some(priority) = update.priority {
            task.priority = priority;
        }

        match update.due {
            DueChange::Keep => {}
            DueChange::Set(due) => task.due = Some(due),
            DueChange::Clear => task.due = None,
        }

        for tag in added_tags {
            if !task.tags.contains(&tag) {
                task.tags.push(tag);
            }
        }
        for tag in &removed_tags {
            task.tags.retain(|existing| existing != tag);
        }

        Ok(task.clone())
    }

    /// Marque une tâche comme terminée.
    pub fn complete(&mut self, id: u64) -> Result<Task> {
        let task = self.get_mut(id)?;
        task.complete();
        Ok(task.clone())
    }

    /// Rouvre une tâche terminée.
    pub fn reopen(&mut self, id: u64) -> Result<Task> {
        let task = self.get_mut(id)?;
        task.reopen();
        Ok(task.clone())
    }

    /// Supprime une tâche et la renvoie.
    pub fn remove(&mut self, id: u64) -> Result<Task> {
        let index = self
            .tasks
            .iter()
            .position(|task| task.id == id)
            .with_context(|| format!("aucune tâche avec l'identifiant #{id}"))?;

        Ok(self.tasks.remove(index))
    }

    /// Supprime toutes les tâches terminées et renvoie leur nombre.
    pub fn clear_done(&mut self) -> usize {
        let before = self.tasks.len();
        self.tasks.retain(|task| !task.done);
        before - self.tasks.len()
    }

    /// Renvoie les tâches correspondant au filtre, triées par identifiant.
    pub fn tasks(&self, filter: Filter) -> Vec<&Task> {
        self.tasks_with_tag(filter, None)
    }

    /// Renvoie les tâches correspondant au filtre et, si fourni, à l'étiquette.
    pub fn tasks_with_tag(&self, filter: Filter, tag: Option<&str>) -> Vec<&Task> {
        let tag = match tag {
            Some(tag) => match normalize_tag(tag) {
                Ok(tag) => Some(tag),
                Err(_) => return Vec::new(),
            },
            None => None,
        };

        let mut tasks: Vec<&Task> = self
            .tasks
            .iter()
            .filter(|task| {
                filter.matches(task)
                    && tag
                        .as_ref()
                        .is_none_or(|wanted| task.tags.iter().any(|tag| tag == wanted))
            })
            .collect();
        tasks.sort_by_key(|task| task.id);

        tasks
    }

    /// Renvoie une tâche par son identifiant.
    pub fn get(&self, id: u64) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    fn get_mut(&mut self, id: u64) -> Result<&mut Task> {
        self.tasks
            .iter_mut()
            .find(|task| task.id == id)
            .with_context(|| format!("aucune tâche avec l'identifiant #{id}"))
    }

    /// Nombre total de tâches.
    pub fn len(&self) -> usize {
        self.tasks.len()
    }

    /// Vrai si le magasin ne contient aucune tâche.
    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }

    /// Nombre de tâches terminées.
    pub fn done_count(&self) -> usize {
        self.tasks.iter().filter(|task| task.done).count()
    }

    /// Nombre de tâches en cours.
    pub fn pending_count(&self) -> usize {
        self.len() - self.done_count()
    }

    /// Garantit que `next_id` reste supérieur à tous les identifiants existants.
    fn repair_next_id(&mut self) {
        let max_id = self.tasks.iter().map(|task| task.id).max().unwrap_or(0);
        self.next_id = self.next_id.max(max_id + 1);
    }
}

/// Normalise une étiquette : sans `#`, sans espaces superflus, en minuscules.
pub fn normalize_tag(tag: &str) -> Result<String> {
    let tag = tag.trim().trim_start_matches('#').trim();
    if tag.is_empty() {
        bail!("une étiquette ne peut pas être vide");
    }
    if tag.chars().any(char::is_whitespace) {
        bail!("l'étiquette « {tag} » ne peut pas contenir d'espace");
    }
    Ok(tag.to_lowercase())
}

fn normalize_tags(tags: &[String]) -> Result<Vec<String>> {
    let mut normalized: Vec<String> = Vec::with_capacity(tags.len());
    for tag in tags {
        let tag = normalize_tag(tag)?;
        if !normalized.contains(&tag) {
            normalized.push(tag);
        }
    }
    Ok(normalized)
}

fn temporary_path(path: &Path) -> PathBuf {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    PathBuf::from(tmp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn temp_store() -> (TempDir, PathBuf) {
        let dir = TempDir::new().expect("répertoire temporaire");
        let path = dir.path().join("tasks.json");
        (dir, path)
    }

    fn add(store: &mut Store, title: &str) {
        store
            .add(title, Priority::Normal, None, &[])
            .expect("ajout de tâche");
    }

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn add_assigns_incrementing_ids() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();

        let first = store.add("Première", Priority::Normal, None, &[]).unwrap();
        add(&mut store, "Deuxième");

        assert_eq!(first.id, 1);
        assert_eq!(store.get(2).unwrap().title, "Deuxième");
        assert_eq!(store.len(), 2);
        assert_eq!(store.pending_count(), 2);
    }

    #[test]
    fn add_trims_title() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();

        let task = store
            .add("  Acheter du pain  ", Priority::Normal, None, &[])
            .unwrap();

        assert_eq!(task.title, "Acheter du pain");
    }

    #[test]
    fn add_rejects_empty_title() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();

        assert!(store.add("", Priority::Normal, None, &[]).is_err());
        assert!(store.add("   ", Priority::Normal, None, &[]).is_err());
        assert!(store.is_empty());
    }

    #[test]
    fn add_stores_priority_due_and_normalized_tags() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        let tags = vec![
            "#Maison".to_owned(),
            "  maison ".to_owned(),
            "Boulot".to_owned(),
        ];

        let task = store
            .add(
                "Tâche complète",
                Priority::High,
                Some(date(2026, 12, 15)),
                &tags,
            )
            .unwrap();

        assert_eq!(task.priority, Priority::High);
        assert_eq!(task.due, Some(date(2026, 12, 15)));
        assert_eq!(task.tags, vec!["maison", "boulot"]);
    }

    #[test]
    fn add_rejects_invalid_tags() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();

        assert!(
            store
                .add("T", Priority::Normal, None, &["   #  ".to_owned()])
                .is_err()
        );
        assert!(
            store
                .add("T", Priority::Normal, None, &["mon tag".to_owned()])
                .is_err()
        );
        assert!(store.is_empty());
    }

    #[test]
    fn save_then_open_roundtrips_metadata() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        store
            .add(
                "Persister",
                Priority::Low,
                Some(date(2027, 1, 3)),
                &["maison".to_owned()],
            )
            .unwrap();
        store.complete(1).unwrap();
        store.save(&path).unwrap();

        let reloaded = Store::open(&path).unwrap();
        let task = reloaded.get(1).unwrap();

        assert_eq!(task.title, "Persister");
        assert_eq!(task.priority, Priority::Low);
        assert_eq!(task.due, Some(date(2027, 1, 3)));
        assert_eq!(task.tags, vec!["maison"]);
        assert!(task.done);
        assert!(task.completed_at.is_some());
        assert_eq!(reloaded.done_count(), 1);
    }

    #[test]
    fn save_creates_parent_directories_and_cleans_up_temporary_file() {
        let (dir, _path) = temp_store();
        let path = dir.path().join("nested/deep/tasks.json");
        let store = Store::default();

        store.save(&path).unwrap();

        assert!(path.exists());
        assert!(!dir.path().join("nested/deep/tasks.json.tmp").exists());
    }

    #[test]
    fn complete_and_reopen_are_idempotent() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        add(&mut store, "Basculer");

        let completed = store.complete(1).unwrap();
        assert!(completed.done);
        assert!(completed.completed_at.is_some());

        let reopened = store.reopen(1).unwrap();
        assert!(!reopened.done);
        assert!(reopened.completed_at.is_none());
    }

    #[test]
    fn unknown_id_is_an_error() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        add(&mut store, "Seule tâche");

        let error = store.complete(99).unwrap_err().to_string();

        assert!(error.contains("#99"));
        assert!(store.remove(99).is_err());
        assert!(store.reopen(99).is_err());
        assert!(store.update(99, &TaskUpdate::default()).is_err());
    }

    #[test]
    fn filter_selects_the_right_tasks() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        add(&mut store, "En cours");
        add(&mut store, "Terminée");
        add(&mut store, "Encore en cours");
        store.complete(2).unwrap();

        let pending: Vec<u64> = store.tasks(Filter::Pending).iter().map(|t| t.id).collect();
        let done: Vec<u64> = store.tasks(Filter::Done).iter().map(|t| t.id).collect();
        let all = store.tasks(Filter::All).len();

        assert_eq!(pending, vec![1, 3]);
        assert_eq!(done, vec![2]);
        assert_eq!(all, 3);
    }

    #[test]
    fn filter_by_tag_is_case_insensitive() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        store
            .add("Maison", Priority::Normal, None, &["Maison".to_owned()])
            .unwrap();
        store
            .add("Boulot", Priority::Normal, None, &["boulot".to_owned()])
            .unwrap();

        let filtered: Vec<u64> = store
            .tasks_with_tag(Filter::All, Some("#MAISON"))
            .iter()
            .map(|t| t.id)
            .collect();

        assert_eq!(filtered, vec![1]);
        assert!(store.tasks_with_tag(Filter::All, Some("")).is_empty());
    }

    #[test]
    fn remove_deletes_task() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        add(&mut store, "À supprimer");

        let removed = store.remove(1).unwrap();

        assert_eq!(removed.title, "À supprimer");
        assert!(store.is_empty());
    }

    #[test]
    fn removed_ids_are_not_reused() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        add(&mut store, "Un");
        add(&mut store, "Deux");
        store.remove(2).unwrap();

        let next = store.add("Trois", Priority::Normal, None, &[]).unwrap();

        assert_eq!(next.id, 3);
    }

    #[test]
    fn clear_done_keeps_pending_tasks() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        add(&mut store, "Un");
        add(&mut store, "Deux");
        add(&mut store, "Trois");
        store.complete(1).unwrap();
        store.complete(3).unwrap();

        let removed = store.clear_done();

        assert_eq!(removed, 2);
        assert_eq!(store.len(), 1);
        assert_eq!(store.tasks(Filter::Pending)[0].title, "Deux");
    }

    #[test]
    fn update_changes_all_fields() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        add(&mut store, "Ancien titre");

        let update = TaskUpdate {
            title: Some("  Nouveau titre  ".to_owned()),
            priority: Some(Priority::High),
            due: DueChange::Set(date(2026, 12, 20)),
            add_tags: vec!["#Travail".to_owned(), "travail".to_owned()],
            remove_tags: vec![],
        };
        let task = store.update(1, &update).unwrap();

        assert_eq!(task.title, "Nouveau titre");
        assert_eq!(task.priority, Priority::High);
        assert_eq!(task.due, Some(date(2026, 12, 20)));
        assert_eq!(task.tags, vec!["travail"]);
    }

    #[test]
    fn update_can_clear_due_date_and_remove_tags() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        store
            .add(
                "Tâche",
                Priority::Normal,
                Some(date(2026, 12, 20)),
                &["maison".to_owned(), "urgent".to_owned()],
            )
            .unwrap();

        let update = TaskUpdate {
            due: DueChange::Clear,
            remove_tags: vec!["#MAISON".to_owned()],
            ..TaskUpdate::default()
        };
        let task = store.update(1, &update).unwrap();

        assert!(task.due.is_none());
        assert_eq!(task.tags, vec!["urgent"]);
    }

    #[test]
    fn update_requires_at_least_one_change() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        add(&mut store, "Tâche");

        let error = store
            .update(1, &TaskUpdate::default())
            .unwrap_err()
            .to_string();

        assert!(error.contains("aucune modification"));
    }

    #[test]
    fn update_rejects_empty_title_and_invalid_tags() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        add(&mut store, "Tâche");

        let empty_title = TaskUpdate {
            title: Some("   ".to_owned()),
            ..TaskUpdate::default()
        };
        assert!(store.update(1, &empty_title).is_err());

        let bad_tag = TaskUpdate {
            add_tags: vec!["deux mots".to_owned()],
            ..TaskUpdate::default()
        };
        assert!(store.update(1, &bad_tag).is_err());
    }

    #[test]
    fn missing_file_starts_empty() {
        let (_dir, path) = temp_store();

        let store = Store::open(&path).unwrap();

        assert!(store.is_empty());
    }

    #[test]
    fn empty_file_starts_empty() {
        let (_dir, path) = temp_store();
        fs::write(&path, "   \n").unwrap();

        let store = Store::open(&path).unwrap();

        assert!(store.is_empty());
    }

    #[test]
    fn invalid_json_is_an_error() {
        let (_dir, path) = temp_store();
        fs::write(&path, "{ ceci n'est pas du JSON").unwrap();

        let error = Store::open(&path).unwrap_err().to_string();

        assert!(error.contains("invalide"));
    }

    #[test]
    fn legacy_file_without_next_id_or_new_fields_is_repaired() {
        let (_dir, path) = temp_store();
        fs::write(
            &path,
            r#"{"tasks":[{"id":5,"title":"Ancienne","done":false,"created_at":"2026-01-01T10:00:00Z"}]}"#,
        )
        .unwrap();

        let mut store = Store::open(&path).unwrap();
        let legacy = store.get(5).unwrap();
        assert_eq!(legacy.priority, Priority::Normal);
        assert!(legacy.due.is_none());
        assert!(legacy.tags.is_empty());

        let task = store.add("Nouvelle", Priority::Normal, None, &[]).unwrap();

        assert_eq!(task.id, 6);
        assert_eq!(store.len(), 2);
    }
}
