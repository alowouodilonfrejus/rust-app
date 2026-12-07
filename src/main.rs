use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use rust_app::cli::{Cli, Command};
use rust_app::store::{Filter, Store};

fn main() {
    if let Err(error) = run() {
        eprintln!("Erreur : {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let path = storage_path(cli.file);
    let mut store = Store::open(&path)?;

    match cli.command {
        Command::Add { title } => {
            let task = store.add(&title)?;
            store.save(&path)?;
            println!("Tâche #{} ajoutée : {}", task.id, task.title);
        }
        Command::List { filter } => {
            print_tasks(&store, Filter::from(filter));
        }
        Command::Done { id } => {
            let was_done = store.get(id).is_some_and(|task| task.done);
            let task = store.complete(id)?;
            store.save(&path)?;
            if was_done {
                println!("La tâche #{} était déjà terminée.", task.id);
            } else {
                println!("Tâche #{} terminée : {}", task.id, task.title);
            }
        }
        Command::Reopen { id } => {
            let task = store.reopen(id)?;
            store.save(&path)?;
            println!("Tâche #{} rouverte : {}", task.id, task.title);
        }
        Command::Edit { id, title } => {
            let task = store.edit(id, &title)?;
            store.save(&path)?;
            println!("Tâche #{} renommée : {}", task.id, task.title);
        }
        Command::Remove { id } => {
            let task = store.remove(id)?;
            store.save(&path)?;
            println!("Tâche #{} supprimée : {}", task.id, task.title);
        }
        Command::Clear => {
            let removed = store.clear_done();
            store.save(&path)?;
            if removed == 0 {
                println!("Aucune tâche terminée à supprimer.");
            } else {
                println!("{removed} tâche(s) terminée(s) supprimée(s).");
            }
        }
    }

    Ok(())
}

/// Fichier de stockage : celui fourni par `--file`, sinon le répertoire de données XDG.
fn storage_path(explicit: Option<PathBuf>) -> PathBuf {
    explicit.unwrap_or_else(|| {
        let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("rust-app").join("tasks.json")
    })
}

fn print_tasks(store: &Store, filter: Filter) {
    let tasks = store.tasks(filter);

    if tasks.is_empty() {
        let message = match filter {
            Filter::Pending => "Aucune tâche en cours.",
            Filter::Done => "Aucune tâche terminée.",
            Filter::All => "Aucune tâche.",
        };
        println!("{message}");
        return;
    }

    let width = tasks
        .iter()
        .map(|task| task.id.to_string().len())
        .max()
        .unwrap_or(1);

    for task in &tasks {
        let mark = if task.done { "x" } else { " " };
        let detail = match task.completed_local() {
            Some(done_at) => format!("terminée le {done_at}"),
            None => format!("créée le {}", task.created_local()),
        };
        println!(
            "  #{:<width$} [{mark}] {}  ({detail})",
            task.id,
            task.title,
            width = width
        );
    }

    println!();
    println!(
        "Total : {} tâche(s), {} en cours, {} terminée(s).",
        store.len(),
        store.pending_count(),
        store.done_count()
    );
}
