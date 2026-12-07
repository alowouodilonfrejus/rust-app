use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

use crate::store::Filter;

/// Gestionnaire de tâches en ligne de commande.
#[derive(Debug, Parser)]
#[command(
    name = "rust-app",
    version,
    about = "Un gestionnaire de tâches en ligne de commande"
)]
pub struct Cli {
    /// Fichier de stockage JSON (par défaut : répertoire de données de l'utilisateur).
    #[arg(long, global = true, value_name = "FICHIER")]
    pub file: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Ajoute une tâche.
    Add {
        /// Titre de la tâche.
        title: String,
    },
    /// Liste les tâches (en cours par défaut).
    List {
        /// Quelles tâches afficher.
        #[arg(value_enum, default_value_t = ListFilter::Pending)]
        filter: ListFilter,
    },
    /// Marque une tâche comme terminée.
    Done {
        /// Identifiant de la tâche.
        id: u64,
    },
    /// Rouvre une tâche terminée.
    Reopen {
        /// Identifiant de la tâche.
        id: u64,
    },
    /// Modifie le titre d'une tâche.
    Edit {
        /// Identifiant de la tâche.
        id: u64,
        /// Nouveau titre.
        title: String,
    },
    /// Supprime une tâche.
    Remove {
        /// Identifiant de la tâche.
        id: u64,
    },
    /// Supprime toutes les tâches terminées.
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum)]
pub enum ListFilter {
    /// Tâches en cours.
    #[default]
    Pending,
    /// Tâches terminées.
    Done,
    /// Toutes les tâches.
    All,
}

impl From<ListFilter> for Filter {
    fn from(filter: ListFilter) -> Self {
        match filter {
            ListFilter::Pending => Filter::Pending,
            ListFilter::Done => Filter::Done,
            ListFilter::All => Filter::All,
        }
    }
}
