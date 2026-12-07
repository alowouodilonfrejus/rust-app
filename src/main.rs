use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::Local;
use clap::{CommandFactory, Parser};
use clap_complete::Shell;
use rust_app::cli::{Cli, Command};
use rust_app::store::{DueChange, Filter, Store, TaskUpdate, normalize_tag};
use rust_app::style::Palette;
use rust_app::task::{Priority, Task, format_date, sort_tasks};

fn main() {
    if let Err(error) = run() {
        eprintln!("Erreur : {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let Cli {
        file,
        no_color,
        command,
    } = Cli::parse();
    let palette = Palette::new(no_color);

    // Les commandes qui ne manipulent pas directement le magasin sont traitées avant.
    let command = match command {
        Command::Completions { shell } => {
            print_completions(shell);
            return Ok(());
        }
        Command::Serve { port, open } => {
            let path = storage_path(file.clone());
            let store = Store::open(&path)?;
            return serve(store, path, port, open);
        }
        command => command,
    };

    let path = storage_path(file);
    let mut store = Store::open(&path)?;

    execute(command, &mut store, &path, palette)
}

fn execute(command: Command, store: &mut Store, path: &Path, palette: Palette) -> Result<()> {
    match command {
        Command::Add {
            title,
            priority,
            due,
            tags,
        } => {
            let task = store.add(&title, priority, due, &tags)?;
            store.save(path)?;
            println!("Tâche #{} ajoutée : {}", task.id, task.title);
        }
        Command::List { filter, tag, sort } => {
            let tag = match tag {
                Some(tag) => Some(normalize_tag(&tag)?),
                None => None,
            };
            let filter = Filter::from(filter);
            let mut tasks = store.tasks_with_tag(filter, tag.as_deref());
            sort_tasks(&mut tasks, sort);
            print_tasks(store, &tasks, filter, palette);
        }
        Command::Done { id } => {
            let was_done = store.get(id).is_some_and(|task| task.done);
            let task = store.complete(id)?;
            store.save(path)?;
            if was_done {
                println!("La tâche #{} était déjà terminée.", task.id);
            } else {
                println!("Tâche #{} terminée : {}", task.id, task.title);
            }
        }
        Command::Reopen { id } => {
            let task = store.reopen(id)?;
            store.save(path)?;
            println!("Tâche #{} rouverte : {}", task.id, task.title);
        }
        Command::Edit {
            id,
            title,
            priority,
            due,
            clear_due,
            add_tag,
            remove_tag,
        } => {
            let due = if clear_due {
                DueChange::Clear
            } else if let Some(due) = due {
                DueChange::Set(due)
            } else {
                DueChange::Keep
            };
            let update = TaskUpdate {
                title,
                priority,
                due,
                add_tags: add_tag,
                remove_tags: remove_tag,
            };
            let task = store.update(id, &update)?;
            store.save(path)?;
            println!("Tâche #{} mise à jour : {}", task.id, task.title);
        }
        Command::Remove { id } => {
            let task = store.remove(id)?;
            store.save(path)?;
            println!("Tâche #{} supprimée : {}", task.id, task.title);
        }
        Command::Clear => {
            let removed = store.clear_done();
            store.save(path)?;
            if removed == 0 {
                println!("Aucune tâche terminée à supprimer.");
            } else {
                println!("{removed} tâche(s) terminée(s) supprimée(s).");
            }
        }
        Command::Completions { .. } => unreachable!("traité avant l'ouverture du magasin"),
        Command::Serve { .. } => unreachable!("traité avant l'ouverture du magasin"),
    }

    Ok(())
}

fn serve(store: Store, path: PathBuf, port: u16, open: bool) -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("impossible de démarrer le runtime asynchrone")?;

    runtime.block_on(rust_app::web::serve(store, path, port, open))
}

/// Fichier de stockage : celui fourni par `--file`, sinon le répertoire de données XDG.
fn storage_path(explicit: Option<PathBuf>) -> PathBuf {
    explicit.unwrap_or_else(|| {
        let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("rust-app").join("tasks.json")
    })
}

fn print_tasks(store: &Store, tasks: &[&Task], filter: Filter, palette: Palette) {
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
    let today = Local::now().date_naive();

    for task in tasks {
        let mark = if task.done {
            palette.green("[x]")
        } else {
            "[ ]".to_owned()
        };
        let mut line = format!("  #{:<width$} {mark} ", task.id, width = width);

        match task.priority {
            Priority::High => {
                line.push_str(&palette.red_bold(format!("[{}]", task.priority.label())));
                line.push(' ');
            }
            Priority::Low => {
                line.push_str(&palette.dim(format!("[{}]", task.priority.label())));
                line.push(' ');
            }
            Priority::Normal => {}
        }

        if task.done {
            line.push_str(&palette.dim(&task.title));
        } else {
            line.push_str(&task.title);
        }

        for tag in &task.tags {
            line.push_str(&palette.cyan(format!(" #{tag}")));
        }

        println!("{line}");

        let mut details = format!("créée le {}", task.created_local());
        if let Some(done_at) = task.completed_local() {
            details.push_str(&format!(" · terminée le {done_at}"));
        }
        if let Some(due) = task.due {
            if task.is_overdue(today) {
                details.push_str(&format!(" · en retard depuis le {}", format_date(due)));
            } else if task.done {
                details.push_str(&format!(" · échéance était le {}", format_date(due)));
            } else {
                details.push_str(&format!(" · échéance le {}", format_date(due)));
            }
        }

        let details = if task.is_overdue(today) {
            palette.red_bold(details)
        } else {
            palette.dim(details)
        };
        println!("      {details}");
    }

    let overdue = store
        .tasks(Filter::Pending)
        .iter()
        .filter(|task| task.is_overdue(today))
        .count();

    println!();
    if overdue > 0 {
        println!(
            "Total : {} tâche(s), {} en cours ({} en retard), {} terminée(s).",
            store.len(),
            store.pending_count(),
            overdue,
            store.done_count()
        );
    } else {
        println!(
            "Total : {} tâche(s), {} en cours, {} terminée(s).",
            store.len(),
            store.pending_count(),
            store.done_count()
        );
    }
}

fn print_completions(shell: Shell) {
    let mut command = Cli::command();
    let name = command.get_name().to_string();
    clap_complete::generate(shell, &mut command, name, &mut std::io::stdout());
}
