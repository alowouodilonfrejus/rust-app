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
fn add_stores_priority_due_date_and_tags() {
    let dir = new_dir();

    app(&dir)
        .args([
            "add",
            "--priority",
            "high",
            "--due",
            "2099-12-31",
            "--tag",
            "Maison",
            "--tag",
            "urgent",
            "Payer le loyer",
        ])
        .assert()
        .success();

    app(&dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("[haute]"))
        .stdout(predicate::str::contains("#maison"))
        .stdout(predicate::str::contains("#urgent"))
        .stdout(predicate::str::contains("échéance le 31/12/2099"))
        .stdout(
            predicate::str::contains("[haute]").and(predicate::str::contains("Payer le loyer")),
        );
}

#[test]
fn low_priority_is_shown_but_normal_is_not() {
    let dir = new_dir();

    app(&dir)
        .args(["add", "--priority", "low", "Tâche basse"])
        .assert()
        .success();
    app(&dir).args(["add", "Tâche normale"]).assert().success();

    app(&dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("[basse] Tâche basse"))
        .stdout(predicate::str::contains("[normale]").not());
}

#[test]
fn list_can_filter_by_tag() {
    let dir = new_dir();

    app(&dir)
        .args(["add", "--tag", "maison", "Sortir les poubelles"])
        .assert()
        .success();
    app(&dir)
        .args(["add", "--tag", "boulot", "Répondre aux mails"])
        .assert()
        .success();

    app(&dir)
        .args(["list", "--tag", "#MAISON"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Sortir les poubelles"))
        .stdout(predicate::str::contains("Répondre aux mails").not());
}

#[test]
fn list_can_sort_by_due_date() {
    let dir = new_dir();

    app(&dir)
        .args(["add", "--due", "2099-02-01", "Tardive"])
        .assert()
        .success();
    app(&dir)
        .args(["add", "--due", "2099-01-01", "Urgente"])
        .assert()
        .success();

    let assert = app(&dir)
        .args(["list", "all", "--sort", "due"])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);

    let urgent = stdout.find("Urgente").expect("Urgente absente");
    let late = stdout.find("Tardive").expect("Tardive absente");
    assert!(urgent < late, "tri par échéance incorrect :\n{stdout}");
}

#[test]
fn overdue_tasks_are_flagged() {
    let dir = new_dir();

    app(&dir)
        .args(["add", "--due", "2000-01-01", "Tâche en retard"])
        .assert()
        .success();

    app(&dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("en retard depuis le 01/01/2000"))
        .stdout(predicate::str::contains("1 en retard"));
}

#[test]
fn edit_updates_priority_due_date_and_tags() {
    let dir = new_dir();

    app(&dir)
        .args(["add", "Tâche à modifier"])
        .assert()
        .success();

    app(&dir)
        .args([
            "edit",
            "1",
            "--priority",
            "low",
            "--due",
            "2099-05-05",
            "--add-tag",
            "maison",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Tâche #1 mise à jour"));

    app(&dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("[basse]"))
        .stdout(predicate::str::contains("#maison"))
        .stdout(predicate::str::contains("échéance le 05/05/2099"));

    app(&dir)
        .args(["edit", "1", "--clear-due", "--remove-tag", "maison"])
        .assert()
        .success();

    app(&dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("échéance").not())
        .stdout(predicate::str::contains("#maison").not());
}

#[test]
fn edit_without_changes_fails() {
    let dir = new_dir();

    app(&dir).args(["add", "Tâche"]).assert().success();

    app(&dir)
        .args(["edit", "1"])
        .assert()
        .failure()
        .code(1)
        .stderr(predicate::str::contains("aucune modification"));
}

#[test]
fn invalid_tag_is_rejected() {
    let dir = new_dir();

    app(&dir)
        .args(["add", "--tag", "deux mots", "Tâche"])
        .assert()
        .failure()
        .code(1)
        .stderr(predicate::str::contains("espace"));

    app(&dir)
        .args(["list", "--tag", ""])
        .assert()
        .failure()
        .code(1)
        .stderr(predicate::str::contains("étiquette"));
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
        .stdout(predicate::str::contains("Tâche #1 mise à jour"));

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
fn piped_output_contains_no_ansi_escape_codes() {
    let dir = new_dir();

    app(&dir)
        .args(["add", "--priority", "high", "Tâche"])
        .assert()
        .success();

    app(&dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("\u{1b}[").not());
}

#[test]
fn completions_are_generated_without_creating_the_store() {
    let dir = new_dir();
    let store = dir.path().join("tasks.json");

    let mut command = Command::cargo_bin("rust-app").expect("binaire rust-app introuvable");
    command
        .arg("--file")
        .arg(&store)
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(predicate::str::contains("rust-app"));

    assert!(
        !store.exists(),
        "le fichier de tâches ne doit pas être créé"
    );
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
        .stdout(predicate::str::contains("clear"))
        .stdout(predicate::str::contains("serve"))
        .stdout(predicate::str::contains("completions"));
}
