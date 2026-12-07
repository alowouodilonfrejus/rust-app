use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::{Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::Mutex;

use crate::store::{DueChange, Filter, Store, TaskUpdate, normalize_tag};
use crate::task::{Priority, SortOrder, Task, sort_tasks};

const INDEX_HTML: &str = include_str!("web/index.html");

/// État partagé par toutes les requêtes HTTP.
#[derive(Clone)]
struct AppState {
    store: Arc<Mutex<Store>>,
    path: PathBuf,
}

/// Lance l'interface web locale sur `127.0.0.1:port`.
pub async fn serve(store: Store, path: PathBuf, port: u16, open: bool) -> Result<()> {
    let state = AppState {
        store: Arc::new(Mutex::new(store)),
        path,
    };
    let app = router(state);
    let listener = TcpListener::bind(("127.0.0.1", port))
        .await
        .with_context(|| {
            format!("impossible d'écouter sur 127.0.0.1:{port} (port déjà utilisé ?)")
        })?;
    let address = listener
        .local_addr()
        .context("impossible de connaître l'adresse d'écoute")?;

    println!("Interface web : http://{address}");
    if open {
        open_browser(&format!("http://{address}"));
    }

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("le serveur web s'est arrêté sur une erreur")
}

fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/api/tasks", get(list_tasks).post(create_task))
        .route("/api/clear-done", post(clear_done))
        .route("/api/tasks/{id}", patch(update_task).delete(delete_task))
        .with_state(state)
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

/// Ouvre l'URL dans le navigateur par défaut, sans bloquer ni échouer si absent.
fn open_browser(url: &str) {
    #[cfg(target_os = "linux")]
    let (program, arguments) = ("xdg-open", vec![url]);
    #[cfg(target_os = "macos")]
    let (program, arguments) = ("open", vec![url]);
    #[cfg(target_os = "windows")]
    let (program, arguments) = ("cmd", vec!["/C", "start", "", url]);
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    let (program, arguments) = ("true", vec![url]);

    let _ = std::process::Command::new(program).args(arguments).spawn();
}

async fn index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    filter: Option<String>,
    tag: Option<String>,
    sort: Option<String>,
}

#[derive(Debug, Serialize)]
struct TaskListResponse {
    tasks: Vec<Task>,
    total: usize,
    pending: usize,
    done: usize,
    overdue: usize,
    tags: Vec<String>,
}

async fn list_tasks(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<TaskListResponse>, AppError> {
    let filter = parse_filter(query.filter.as_deref())?;
    let sort = parse_sort(query.sort.as_deref())?;
    let tag = match query.tag.as_deref() {
        Some(tag) => Some(normalize_tag(tag)?),
        None => None,
    };

    let store = state.store.lock().await;
    let mut tasks = store.tasks_with_tag(filter, tag.as_deref());
    sort_tasks(&mut tasks, sort);

    let today = Local::now().date_naive();
    let overdue = store
        .tasks(Filter::Pending)
        .iter()
        .filter(|task| task.is_overdue(today))
        .count();
    let tags = store
        .tasks(Filter::All)
        .iter()
        .flat_map(|task| task.tags.iter().cloned())
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect();

    Ok(Json(TaskListResponse {
        tasks: tasks.into_iter().cloned().collect(),
        total: store.len(),
        pending: store.pending_count(),
        done: store.done_count(),
        overdue,
        tags,
    }))
}

#[derive(Debug, Deserialize)]
struct CreateTaskInput {
    title: String,
    #[serde(default)]
    priority: Priority,
    due: Option<NaiveDate>,
    #[serde(default)]
    tags: Vec<String>,
}

async fn create_task(
    State(state): State<AppState>,
    Json(input): Json<CreateTaskInput>,
) -> Result<(StatusCode, Json<Task>), AppError> {
    let mut store = state.store.lock().await;
    let task = store.add(&input.title, input.priority, input.due, &input.tags)?;
    store.save(&state.path)?;

    Ok((StatusCode::CREATED, Json(task)))
}

#[derive(Debug, Deserialize)]
struct UpdateTaskInput {
    done: Option<bool>,
    title: Option<String>,
    priority: Option<Priority>,
    due: Option<NaiveDate>,
    #[serde(default)]
    clear_due: bool,
    #[serde(default)]
    add_tags: Vec<String>,
    #[serde(default)]
    remove_tags: Vec<String>,
}

async fn update_task(
    State(state): State<AppState>,
    Path(id): Path<u64>,
    Json(input): Json<UpdateTaskInput>,
) -> Result<Json<Task>, AppError> {
    let update = TaskUpdate {
        title: input.title,
        priority: input.priority,
        due: if input.clear_due {
            DueChange::Clear
        } else if let Some(due) = input.due {
            DueChange::Set(due)
        } else {
            DueChange::Keep
        },
        add_tags: input.add_tags,
        remove_tags: input.remove_tags,
    };

    let mut store = state.store.lock().await;
    if let Some(done) = input.done {
        if done {
            store.complete(id)?;
        } else {
            store.reopen(id)?;
        }
    }
    if !update.is_empty() {
        store.update(id, &update)?;
    }

    let task = store
        .get(id)
        .cloned()
        .with_context(|| format!("aucune tâche avec l'identifiant #{id}"))?;
    store.save(&state.path)?;

    Ok(Json(task))
}

async fn delete_task(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<StatusCode, AppError> {
    let mut store = state.store.lock().await;
    store.remove(id)?;
    store.save(&state.path)?;

    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Serialize)]
struct ClearResponse {
    removed: usize,
}

async fn clear_done(State(state): State<AppState>) -> Result<Json<ClearResponse>, AppError> {
    let mut store = state.store.lock().await;
    let removed = store.clear_done();
    store.save(&state.path)?;

    Ok(Json(ClearResponse { removed }))
}

fn parse_filter(value: Option<&str>) -> Result<Filter> {
    match value.unwrap_or("all") {
        "pending" => Ok(Filter::Pending),
        "done" => Ok(Filter::Done),
        "all" => Ok(Filter::All),
        other => bail!("filtre inconnu : {other}"),
    }
}

fn parse_sort(value: Option<&str>) -> Result<SortOrder> {
    match value.unwrap_or("smart") {
        "smart" => Ok(SortOrder::Smart),
        "id" => Ok(SortOrder::Id),
        "priority" => Ok(SortOrder::Priority),
        "due" => Ok(SortOrder::Due),
        other => bail!("tri inconnu : {other}"),
    }
}

/// Erreur applicative convertie en réponse JSON `400`.
struct AppError(anyhow::Error);

impl From<anyhow::Error> for AppError {
    fn from(error: anyhow::Error) -> Self {
        Self(error)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let message = format!("{:#}", self.0);
        (StatusCode::BAD_REQUEST, Json(json!({ "error": message }))).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::header::CONTENT_TYPE;
    use axum::http::{Request, StatusCode};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tempfile::TempDir;
    use tower::ServiceExt;

    fn setup() -> (TempDir, PathBuf, Router) {
        let dir = TempDir::new().expect("répertoire temporaire");
        let path = dir.path().join("tasks.json");
        let store = Store::open(&path).expect("magasin");
        let state = AppState {
            store: Arc::new(Mutex::new(store)),
            path: path.clone(),
        };
        (dir, path, router(state))
    }

    async fn call(app: Router, request: Request<Body>) -> (StatusCode, Vec<u8>) {
        let response = app.oneshot(request).await.expect("réponse HTTP");
        let status = response.status();
        let body = response
            .into_body()
            .collect()
            .await
            .expect("corps de réponse")
            .to_bytes();

        (status, body.to_vec())
    }

    async fn call_json(app: Router, request: Request<Body>) -> (StatusCode, Option<Value>) {
        let (status, body) = call(app, request).await;
        let json = if body.is_empty() {
            None
        } else {
            Some(serde_json::from_slice(&body).expect("JSON valide"))
        };
        (status, json)
    }

    fn get(uri: &str) -> Request<Body> {
        Request::get(uri).body(Body::empty()).expect("requête")
    }

    fn send_json(method: &str, uri: &str, body: Value) -> Request<Body> {
        Request::builder()
            .method(method)
            .uri(uri)
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("requête")
    }

    #[tokio::test]
    async fn index_serves_the_html_page() {
        let (_dir, _path, app) = setup();

        let (status, body) = call(app, get("/")).await;

        assert_eq!(status, StatusCode::OK);
        let html = String::from_utf8(body).expect("UTF-8");
        assert!(html.contains("Mes tâches"));
        assert!(html.contains("/api/tasks"));
    }

    #[tokio::test]
    async fn create_list_and_toggle_tasks() {
        let (_dir, _path, app) = setup();

        let (status, created) = call_json(
            app.clone(),
            send_json(
                "POST",
                "/api/tasks",
                json!({
                    "title": "Payer le loyer",
                    "priority": "high",
                    "due": "2099-12-31",
                    "tags": ["Maison", "#urgent"]
                }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let created = created.expect("tâche créée");
        assert_eq!(created["title"], "Payer le loyer");
        assert_eq!(created["priority"], "high");
        assert_eq!(created["tags"], json!(["maison", "urgent"]));

        let (status, listed) = call_json(app.clone(), get("/api/tasks?filter=all")).await;
        assert_eq!(status, StatusCode::OK);
        let listed = listed.expect("liste");
        assert_eq!(listed["total"], 1);
        assert_eq!(listed["pending"], 1);
        assert_eq!(listed["done"], 0);
        assert_eq!(listed["tags"], json!(["maison", "urgent"]));

        let id = created["id"].as_u64().expect("id");
        let (status, updated) = call_json(
            app.clone(),
            send_json(
                "PATCH",
                &format!("/api/tasks/{id}"),
                json!({ "done": true }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(updated.expect("tâche mise à jour")["done"], true);

        let (_, listed) = call_json(app, get("/api/tasks?filter=all")).await;
        let listed = listed.expect("liste");
        assert_eq!(listed["pending"], 0);
        assert_eq!(listed["done"], 1);
    }

    #[tokio::test]
    async fn changes_are_persisted_to_disk() {
        let (_dir, path, app) = setup();

        let (status, _) = call_json(
            app,
            send_json(
                "POST",
                "/api/tasks",
                json!({ "title": "Persister", "tags": ["web"] }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);

        let store = Store::open(&path).expect("magasin relu");
        let task = store.get(1).expect("tâche persistée");
        assert_eq!(task.title, "Persister");
        assert_eq!(task.tags, vec!["web"]);
    }

    #[tokio::test]
    async fn task_can_be_fully_updated() {
        let (_dir, _path, app) = setup();

        call_json(
            app.clone(),
            send_json("POST", "/api/tasks", json!({ "title": "Ancien titre" })),
        )
        .await;

        let (status, updated) = call_json(
            app.clone(),
            send_json(
                "PATCH",
                "/api/tasks/1",
                json!({
                    "title": "Nouveau titre",
                    "priority": "low",
                    "due": "2099-05-05",
                    "add_tags": ["#Travail"],
                    "remove_tags": []
                }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let updated = updated.expect("tâche mise à jour");
        assert_eq!(updated["title"], "Nouveau titre");
        assert_eq!(updated["priority"], "low");
        assert_eq!(updated["due"], "2099-05-05");
        assert_eq!(updated["tags"], json!(["travail"]));

        let (status, cleared) = call_json(
            app,
            send_json(
                "PATCH",
                "/api/tasks/1",
                json!({ "clear_due": true, "remove_tags": ["travail"] }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let cleared = cleared.expect("tâche nettoyée");
        assert_eq!(cleared["due"], Value::Null);
        assert_eq!(cleared["tags"], json!([]));
    }

    #[tokio::test]
    async fn delete_and_clear_remove_tasks() {
        let (_dir, _path, app) = setup();

        call_json(
            app.clone(),
            send_json("POST", "/api/tasks", json!({"title": "Une"})),
        )
        .await;
        call_json(
            app.clone(),
            send_json("POST", "/api/tasks", json!({"title": "Deux"})),
        )
        .await;
        call_json(
            app.clone(),
            send_json("PATCH", "/api/tasks/1", json!({"done": true})),
        )
        .await;

        let request = Request::delete("/api/tasks/2")
            .body(Body::empty())
            .expect("requête");
        let (status, body) = call(app.clone(), request).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert!(body.is_empty());

        let (status, cleared) =
            call_json(app.clone(), send_json("POST", "/api/clear-done", json!({}))).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(cleared.expect("réponse")["removed"], 1);

        let (_, listed) = call_json(app, get("/api/tasks?filter=all")).await;
        assert_eq!(listed.expect("liste")["total"], 0);
    }

    #[tokio::test]
    async fn validation_errors_are_json_and_explicit() {
        let (_dir, _path, app) = setup();

        let (status, body) = call_json(
            app.clone(),
            send_json("POST", "/api/tasks", json!({ "title": "   " })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(
            body.expect("erreur")["error"]
                .as_str()
                .is_some_and(|message| message.contains("titre"))
        );

        let (status, _) = call_json(app.clone(), get("/api/tasks?filter=nope")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        let (status, _) = call_json(
            app,
            send_json("PATCH", "/api/tasks/99", json!({ "done": true })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
}
