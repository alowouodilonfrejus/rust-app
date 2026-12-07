# rust-app

Un gestionnaire de tâches en ligne de commande écrit en Rust.

- CLI déclarative avec [`clap`](https://docs.rs/clap)
- Persistance JSON avec [`serde`](https://docs.rs/serde) / [`serde_json`](https://docs.rs/serde_json)
- Écriture atomique du fichier (fichier temporaire puis renommage)
- Horodatage des créations et des fins de tâche avec [`chrono`](https://docs.rs/chrono)
- Tests unitaires (logique) et tests d'intégration (binaire)

## Installation

```bash
cargo build --release
# binaire : target/release/rust-app
```

## Utilisation

```bash
rust-app add "Acheter du pain"      # Tâche #1 ajoutée : Acheter du pain
rust-app add "Faire les courses"
rust-app list                       # tâches en cours (filtre par défaut)
rust-app list all                   # toutes les tâches
rust-app done 1                     # marque la tâche #1 comme terminée
rust-app list done                  # tâches terminées
rust-app reopen 1                   # rouvre la tâche #1
rust-app edit 2 "Faire les courses" # renomme la tâche #2
rust-app remove 2                   # supprime la tâche #2
rust-app clear                      # supprime toutes les tâches terminées
```

### Fichier de stockage

Par défaut : `$XDG_DATA_HOME/rust-app/tasks.json` (sous Linux, généralement
`~/.local/share/rust-app/tasks.json`). On peut le changer avec l'option globale
`--file` :

```bash
rust-app --file ./mes-taches.json list
```

## Développement

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Structure

```
src/
├── main.rs     # point d'entrée : conversion CLI → actions du magasin
├── lib.rs      # racine de la bibliothèque
├── cli.rs      # définition de la CLI (clap)
├── task.rs     # structure Task et son comportement
└── store.rs    # chargement/sauvegarde JSON et opérations CRUD
tests/
└── cli.rs      # tests d'intégration du binaire
```
