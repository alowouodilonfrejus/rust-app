use std::path::PathBuf;

use chrono::NaiveDate;
use clap::{Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

use crate::store::Filter;
use crate::task::{Priority, SortOrder};

/// Gestionnaire de tâches en ligne de commande.
#[derive(Debug, Parser)]
#[command(
    name = "rust-app",
    version,
    about = "Un gestionnaire de tâches en ligne de commande",
    long_about = None
)]
pub struct Cli {
    /// Fichier de stockage JSON (par défaut : répertoire de données de l'utilisateur).
    #[arg(long, global = true, value_name = "FICHIER")]
    pub file: Option<PathBuf>,

    /// Désactive la sortie colorée.
    #[arg(long, global = true)]
    pub no_color: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Ajoute une tâche.
    Add {
        /// Titre de la tâche.
        title: String,

        /// Priorité de la tâche.
        #[arg(short, long, value_enum, default_value_t = Priority::Normal)]
        priority: Priority,

        /// Date limite au format AAAA-MM-JJ.
        #[arg(short, long, value_name = "AAAA-MM-JJ")]
        due: Option<NaiveDate>,

        /// Étiquette à associer (répétable).
        #[arg(short = 't', long = "tag", value_name = "TAG")]
        tags: Vec<String>,
    },

    /// Liste les tâches (en cours par défaut).
    List {
        /// Quelles tâches afficher.
        #[arg(value_enum, default_value_t = ListFilter::Pending)]
        filter: ListFilter,

        /// Ne montrer que les tâches portant cette étiquette.
        #[arg(short = 't', long = "tag", value_name = "TAG")]
        tag: Option<String>,

        /// Ordre de tri.
        #[arg(short, long, value_enum, default_value_t = SortOrder::Smart)]
        sort: SortOrder,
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

    /// Modifie une tâche (titre, priorité, échéance, étiquettes).
    Edit {
        /// Identifiant de la tâche.
        id: u64,

        /// Nouveau titre.
        title: Option<String>,

        /// Nouvelle priorité.
        #[arg(short, long, value_enum)]
        priority: Option<Priority>,

        /// Nouvelle échéance au format AAAA-MM-JJ.
        #[arg(short, long, value_name = "AAAA-MM-JJ", conflicts_with = "clear_due")]
        due: Option<NaiveDate>,

        /// Retire l'échéance.
        #[arg(long)]
        clear_due: bool,

        /// Ajoute une étiquette (répétable).
        #[arg(long = "add-tag", value_name = "TAG")]
        add_tag: Vec<String>,

        /// Retire une étiquette (répétable).
        #[arg(long = "remove-tag", value_name = "TAG")]
        remove_tag: Vec<String>,
    },

    /// Supprime une tâche.
    Remove {
        /// Identifiant de la tâche.
        id: u64,
    },

    /// Supprime toutes les tâches terminées.
    Clear,

    /// Lance l'interface web locale.
    Serve {
        /// Port d'écoute sur 127.0.0.1.
        #[arg(short, long, default_value_t = 3000)]
        port: u16,

        /// Ouvre le navigateur une fois le serveur démarré.
        #[arg(long)]
        open: bool,
    },

    /// Génère un script de complétion pour un shell.
    Completions {
        /// Shell cible.
        #[arg(value_enum)]
        shell: Shell,
    },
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
