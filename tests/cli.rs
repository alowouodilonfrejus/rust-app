use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

/// Prépare une invocation du binaire avec un fichier de stockage isolé.
fn app(dir: &TempDir) -> Command {
    let mut command = Command::cargo_bin("rust-app").expect("binaire rust-app introuvable");
    command.arg("--file").arg(dir.path().join("tasks.json"));
    command
}

fn new_dir() -> TempDir {
    TempDir::new().expect("répertoire temporaire")
}

#[test]
fn add_then_list_shows_pending_task() {
    let dir = new_dir();

    app(&dir)
        .args(["add", "Acheter du pain"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Tâche #1 ajoutée : Acheter du pain",
        ));

    app(&dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("[ ] Acheter du pain"))
        .stdout(predicate::str::contains("1 en cours"));
}

#[test]
fn tasks_are_persisted_between_runs() {
    let dir = new_dir();

    app(&dir).args(["add", "Première"]).assert().success();
    app(&dir)
        .args(["add", "Deuxième"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Tâche #2 ajoutée"));

    app(&dir)
        .args(["list", "all"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Première"))
        .stdout(predicate::str::contains("Deuxième"))
        .stdout(predicate::str::contains("2 en cours"));
}

#[test]
fn done_hides_task_from_default_list() {
    let dir = new_dir();

    app(&dir)
        .args(["add", "Faire les courses"])
        .assert()
        .success();
    app(&dir)
        .args(["done", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Tâche #1 terminée"));

    app(&dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("Aucune tâche en cours"));

    app(&dir)
        .args(["list", "done"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[x] Faire les courses"))
        .stdout(predicate::str::contains("terminée le"));

    app(&dir)
        .args(["list", "all"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[x] Faire les courses"));
}

#[test]
fn reopening_a_task_makes_it_pending_again() {
    let dir = new_dir();

    app(&dir).args(["add", "À rouvrir"]).assert().success();
    app(&dir).args(["done", "1"]).assert().success();
    app(&dir)
        .args(["reopen", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Tâche #1 rouverte"));

    app(&dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("[ ] À rouvrir"));
}

#[test]
fn edit_changes_the_title() {
    let dir = new_dir();

    app(&dir).args(["add", "Titre initial"]).assert().success();
    app(&dir)
        .args(["edit", "1", "Titre corrigé"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Tâche #1 renommée"));

    app(&dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("Titre corrigé"))
        .stdout(predicate::str::contains("Titre initial").not());
}

#[test]
fn remove_deletes_a_task() {
    let dir = new_dir();

    app(&dir).args(["add", "Temporaire"]).assert().success();
    app(&dir)
        .args(["remove", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Tâche #1 supprimée"));

    app(&dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("Aucune tâche"));
}

#[test]
fn clear_removes_only_completed_tasks() {
    let dir = new_dir();

    app(&dir).args(["add", "Terminée"]).assert().success();
    app(&dir).args(["add", "En cours"]).assert().success();
    app(&dir).args(["done", "1"]).assert().success();
    app(&dir)
        .arg("clear")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "1 tâche(s) terminée(s) supprimée(s)",
        ));

    app(&dir)
        .args(["list", "all"])
        .assert()
        .success()
        .stdout(predicate::str::contains("En cours"))
        .stdout(predicate::str::contains("Terminée").not());
}

#[test]
fn unknown_id_fails_with_a_clear_message() {
    let dir = new_dir();

    app(&dir)
        .args(["done", "42"])
        .assert()
        .failure()
        .code(1)
        .stderr(predicate::str::contains(
            "aucune tâche avec l'identifiant #42",
        ));
}

#[test]
fn empty_title_is_rejected() {
    let dir = new_dir();

    app(&dir)
        .args(["add", "   "])
        .assert()
        .failure()
        .code(1)
        .stderr(predicate::str::contains("titre"));
}

#[test]
fn help_lists_all_subcommands() {
    let dir = new_dir();

    app(&dir)
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("add"))
        .stdout(predicate::str::contains("list"))
        .stdout(predicate::str::contains("done"))
        .stdout(predicate::str::contains("reopen"))
        .stdout(predicate::str::contains("edit"))
        .stdout(predicate::str::contains("remove"))
        .stdout(predicate::str::contains("clear"));
}
