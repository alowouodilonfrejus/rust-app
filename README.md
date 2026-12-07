# rust-app

Un gestionnaire de tâches en ligne de commande écrit en Rust.

- CLI déclarative avec [`clap`](https://docs.rs/clap) et complétion shell via `clap_complete`
- Persistance JSON avec [`serde`](https://docs.rs/serde) / [`serde_json`](https://docs.rs/serde_json)
- Écriture atomique du fichier (fichier temporaire puis renommage)
- Priorités, échéances, étiquettes et détection des tâches en retard
- Tri intelligent (priorité → échéance → identifiant), sortie colorée ANSI
  (désactivée automatiquement hors terminal ou si `NO_COLOR` est défini)
- Tests unitaires (logique) et tests d'intégration (binaire)

## Installation

```bash
cargo build --release
# binaire : target/release/rust-app
```

## Utilisation

```bash
# Ajout simple
rust-app add "Acheter du pain"

# Ajout avec priorité, échéance et étiquettes
rust-app add "Payer le loyer" --priority high --due 2026-12-15 --tag maison --tag urgent

# Listes
rust-app list                       # tâches en cours, tri intelligent
rust-app list all                   # toutes les tâches
rust-app list done                  # tâches terminées
rust-app list --tag maison          # filtrées par étiquette
rust-app list --sort due            # triées par échéance (id | priority | due | smart)

# Cycle de vie
rust-app done 1                     # marque la tâche #1 comme terminée
rust-app reopen 1                   # rouvre la tâche #1
rust-app remove 2                   # supprime la tâche #2
rust-app clear                      # supprime toutes les tâches terminées

# Modification partielle
rust-app edit 2 "Faire les courses"              # titre
rust-app edit 2 --priority low                    # priorité
rust-app edit 2 --due 2026-12-20                  # échéance
rust-app edit 2 --clear-due                       # retire l'échéance
rust-app edit 2 --add-tag urgent                  # ajoute une étiquette
rust-app edit 2 --remove-tag urgent               # retire une étiquette
```

Les dates sont au format `AAAA-MM-JJ`. Les étiquettes sont normalisées en
minuscules et affichées avec un `#`.

### Fichier de stockage

Par défaut : `$XDG_DATA_HOME/rust-app/tasks.json` (sous Linux, généralement
`~/.local/share/rust-app/tasks.json`). On peut le changer avec l'option globale
`--file` :

```bash
rust-app --file ./mes-taches.json list
```

### Couleurs

La sortie est colorée sur un terminal : tâches terminées en gris, priorités
hautes et retards en rouge, étiquettes en cyan. `--no-color` ou la variable
d'environnement `NO_COLOR` désactivent les couleurs.

### Complétion shell

```bash
# Bash
rust-app completions bash > ~/.local/share/bash-completion/completions/rust-app

# Zsh (dans un dossier de ton $fpath)
rust-app completions zsh > ~/.zfunc/_rust-app

# Fish
rust-app completions fish > ~/.config/fish/completions/rust-app.fish
```

### Interface web locale

```bash
rust-app serve                 # http://127.0.0.1:3000
rust-app serve --open          # ouvre aussi le navigateur
rust-app serve --port 8080     # autre port
```

Ouvre l'adresse affichée dans ton navigateur. La page permet d'ajouter une
tâche (titre, priorité, échéance, étiquettes), de la cocher comme terminée, de
la modifier ou de la supprimer, avec filtres par état et par étiquette. Les
modifications sont écrites immédiatement dans le même fichier `tasks.json` que
la CLI. Le serveur n'écoute que sur `127.0.0.1` (pas d'accès réseau externe) et
s'arrête avec `Ctrl+C`.

## Développement

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Structure

```
src/
├── main.rs     # point d'entrée : conversion CLI → actions du magasin, affichage
├── lib.rs      # racine de la bibliothèque
├── cli.rs      # définition de la CLI (clap)
├── task.rs     # Task, Priority, tri et échéances
├── store.rs    # chargement/sauvegarde JSON et opérations CRUD
├── style.rs    # palette ANSI (respecte NO_COLOR et les redirections)
└── web.rs      # serveur local axum + API JSON
    └── web/index.html  # interface web (HTML/CSS/JS intégré)
tests/
└── cli.rs      # tests d'intégration du binaire
```
