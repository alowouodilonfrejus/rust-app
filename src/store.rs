use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::task::Task;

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
    pub fn add(&mut self, title: &str) -> Result<Task> {
        let title = title.trim();
        if title.is_empty() {
            bail!("le titre d'une tâche ne peut pas être vide");
        }

        let task = Task::new(self.next_id.max(1), title);
        self.next_id = task.id + 1;
        self.tasks.push(task.clone());

        Ok(task)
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

    /// Modifie le titre d'une tâche.
    pub fn edit(&mut self, id: u64, title: &str) -> Result<Task> {
        let title = title.trim();
        if title.is_empty() {
            bail!("le titre d'une tâche ne peut pas être vide");
        }

        let task = self.get_mut(id)?;
        task.title = title.to_owned();

        Ok(task.clone())
    }

    /// Supprime toutes les tâches terminées et renvoie leur nombre.
    pub fn clear_done(&mut self) -> usize {
        let before = self.tasks.len();
        self.tasks.retain(|task| !task.done);
        before - self.tasks.len()
    }

    /// Renvoie les tâches correspondant au filtre, triées par identifiant.
    pub fn tasks(&self, filter: Filter) -> Vec<&Task> {
        let mut tasks: Vec<&Task> = self
            .tasks
            .iter()
            .filter(|task| filter.matches(task))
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

    #[test]
    fn add_assigns_incrementing_ids() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();

        let first = store.add("Première").unwrap();
        let second = store.add("Deuxième").unwrap();

        assert_eq!(first.id, 1);
        assert_eq!(second.id, 2);
        assert_eq!(store.len(), 2);
        assert_eq!(store.pending_count(), 2);
    }

    #[test]
    fn add_trims_title() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();

        let task = store.add("  Acheter du pain  ").unwrap();

        assert_eq!(task.title, "Acheter du pain");
    }

    #[test]
    fn add_rejects_empty_title() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();

        assert!(store.add("").is_err());
        assert!(store.add("   ").is_err());
        assert!(store.is_empty());
    }

    #[test]
    fn save_then_open_roundtrips() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        store.add("Persister").unwrap();
        store.complete(1).unwrap();
        store.save(&path).unwrap();

        let reloaded = Store::open(&path).unwrap();
        let task = reloaded.get(1).unwrap();

        assert_eq!(task.title, "Persister");
        assert!(task.done);
        assert!(task.completed_at.is_some());
        assert_eq!(reloaded.done_count(), 1);
    }

    #[test]
    fn complete_and_reopen_are_idempotent() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        store.add("Basculer").unwrap();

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
        store.add("Seule tâche").unwrap();

        let error = store.complete(99).unwrap_err().to_string();

        assert!(error.contains("#99"));
        assert!(store.remove(99).is_err());
        assert!(store.reopen(99).is_err());
        assert!(store.edit(99, "nouveau").is_err());
    }

    #[test]
    fn filter_selects_the_right_tasks() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        store.add("En cours").unwrap();
        store.add("Terminée").unwrap();
        store.add("Encore en cours").unwrap();
        store.complete(2).unwrap();

        let pending: Vec<u64> = store.tasks(Filter::Pending).iter().map(|t| t.id).collect();
        let done: Vec<u64> = store.tasks(Filter::Done).iter().map(|t| t.id).collect();
        let all = store.tasks(Filter::All).len();

        assert_eq!(pending, vec![1, 3]);
        assert_eq!(done, vec![2]);
        assert_eq!(all, 3);
    }

    #[test]
    fn remove_deletes_task() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        store.add("À supprimer").unwrap();

        let removed = store.remove(1).unwrap();

        assert_eq!(removed.title, "À supprimer");
        assert!(store.is_empty());
    }

    #[test]
    fn removed_ids_are_not_reused() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        store.add("Un").unwrap();
        store.add("Deux").unwrap();
        store.remove(2).unwrap();

        let next = store.add("Trois").unwrap();

        assert_eq!(next.id, 3);
    }

    #[test]
    fn clear_done_keeps_pending_tasks() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        store.add("Un").unwrap();
        store.add("Deux").unwrap();
        store.add("Trois").unwrap();
        store.complete(1).unwrap();
        store.complete(3).unwrap();

        let removed = store.clear_done();

        assert_eq!(removed, 2);
        assert_eq!(store.len(), 1);
        assert_eq!(store.tasks(Filter::Pending)[0].title, "Deux");
    }

    #[test]
    fn edit_changes_title_and_rejects_empty() {
        let (_dir, path) = temp_store();
        let mut store = Store::open(&path).unwrap();
        store.add("Ancien titre").unwrap();

        let edited = store.edit(1, "  Nouveau titre  ").unwrap();
        assert_eq!(edited.title, "Nouveau titre");
        assert!(store.edit(1, "  ").is_err());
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
    fn legacy_file_without_next_id_is_repaired() {
        let (_dir, path) = temp_store();
        fs::write(
            &path,
            r#"{"tasks":[{"id":5,"title":"Ancienne","done":false,"created_at":"2026-01-01T10:00:00Z"}]}"#,
        )
        .unwrap();

        let mut store = Store::open(&path).unwrap();
        let task = store.add("Nouvelle").unwrap();

        assert_eq!(task.id, 6);
        assert_eq!(store.len(), 2);
    }
}
