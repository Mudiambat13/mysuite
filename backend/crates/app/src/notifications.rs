//! API des notifications de l'utilisateur connecté (société active). Chaque utilisateur ne voit que les siennes.

use crate::{
    auth::Auth,
    error::{AppError, AppResult},
    state::AppState,
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/notifications", get(list))
        .route("/notifications/count", get(count))
        .route("/notifications/read-all", post(read_all))
        .route("/notifications/preferences", get(get_prefs).put(set_prefs))
        .route("/notifications/{id}/read", post(read_one))
}

#[derive(Serialize, sqlx::FromRow)]
struct NotificationDto {
    id: Uuid,
    kind: String,
    title: String,
    body: Option<String>,
    link: Option<String>,
    created_at: DateTime<Utc>,
    read: bool,
}

#[derive(Deserialize)]
struct ListQuery {
    unread: Option<bool>,
}

async fn list(
    State(s): State<AppState>,
    auth: Auth,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<NotificationDto>>> {
    let t = auth.tenant()?;
    let rows = sqlx::query_as(
        "SELECT id, kind, title, body, link, created_at, (read_at IS NOT NULL) AS read FROM notifications
         WHERE tenant_id = $1 AND user_id = $2 AND ($3::bool IS NOT TRUE OR read_at IS NULL)
         ORDER BY created_at DESC LIMIT 100",
    )
    .bind(t.tenant_id)
    .bind(auth.user_id)
    .bind(q.unread)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

async fn count(State(s): State<AppState>, auth: Auth) -> AppResult<Json<serde_json::Value>> {
    let t = auth.tenant()?;
    let (n,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM notifications WHERE tenant_id = $1 AND user_id = $2 AND read_at IS NULL",
    )
    .bind(t.tenant_id)
    .bind(auth.user_id)
    .fetch_one(&s.db)
    .await?;
    Ok(Json(json!({"unread": n})))
}

async fn read_one(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    let t = auth.tenant()?;
    let n = sqlx::query("UPDATE notifications SET read_at = COALESCE(read_at, now()) WHERE id = $1 AND tenant_id = $2 AND user_id = $3")
        .bind(id)
        .bind(t.tenant_id)
        .bind(auth.user_id)
        .execute(&s.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(json!({"read": true})))
}

async fn read_all(State(s): State<AppState>, auth: Auth) -> AppResult<Json<serde_json::Value>> {
    let t = auth.tenant()?;
    let n = sqlx::query("UPDATE notifications SET read_at = now() WHERE tenant_id = $1 AND user_id = $2 AND read_at IS NULL")
        .bind(t.tenant_id)
        .bind(auth.user_id)
        .execute(&s.db)
        .await?
        .rows_affected();
    Ok(Json(json!({"marked": n})))
}

#[derive(Serialize)]
struct Prefs {
    email_enabled: bool,
    /// Le serveur a-t-il un SMTP configuré ? Sinon la préférence est enregistrée mais aucun courriel ne part.
    email_available: bool,
}

async fn get_prefs(State(s): State<AppState>, auth: Auth) -> AppResult<Json<Prefs>> {
    let t = auth.tenant()?;
    let row: Option<(bool,)> = sqlx::query_as(
        "SELECT email_enabled FROM notification_preferences WHERE tenant_id = $1 AND user_id = $2",
    )
    .bind(t.tenant_id)
    .bind(auth.user_id)
    .fetch_optional(&s.db)
    .await?;
    Ok(Json(Prefs {
        email_enabled: row.is_some_and(|r| r.0),
        email_available: s.config.smtp.is_some(),
    }))
}

#[derive(Deserialize)]
struct SetPrefs {
    email_enabled: bool,
}

async fn set_prefs(
    State(s): State<AppState>,
    auth: Auth,
    Json(b): Json<SetPrefs>,
) -> AppResult<Json<Prefs>> {
    let t = auth.tenant()?;
    sqlx::query(
        "INSERT INTO notification_preferences (tenant_id, user_id, email_enabled) VALUES ($1,$2,$3)
         ON CONFLICT (tenant_id, user_id) DO UPDATE SET email_enabled = EXCLUDED.email_enabled, updated_at = now()",
    )
    .bind(t.tenant_id)
    .bind(auth.user_id)
    .bind(b.email_enabled)
    .execute(&s.db)
    .await?;
    Ok(Json(Prefs {
        email_enabled: b.email_enabled,
        email_available: s.config.smtp.is_some(),
    }))
}
