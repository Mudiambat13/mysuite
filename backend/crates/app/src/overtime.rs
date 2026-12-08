//! Heures supplémentaires : saisie par employé, mois et palier ; approbation par une seconde personne ; application à
//! une paie. Paliers, coefficients, diviseur horaire et plafond sont paramétrés dans le jeu de règles (versionné et
//! approuvé), jamais ici : cette saisie ne porte que sur le code de palier et le nombre d'heures.

use crate::{
    audit,
    auth::Auth,
    error::{AppError, AppResult, ensure},
    state::AppState,
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use mysuite_shared::permissions::Permission;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/payroll/overtime", get(list))
        .route("/employees/{id}/overtime", post(create))
        .route("/payroll/overtime/{id}/approve", post(approve))
        .route("/payroll/overtime/{id}/cancel", post(cancel))
}

#[derive(Serialize, sqlx::FromRow)]
struct OvertimeDto {
    id: Uuid,
    employee_id: Uuid,
    matricule: String,
    employee_name: String,
    year: i32,
    month: i32,
    tier: String,
    hours: Decimal,
    note: Option<String>,
    status: String,
    created_by: Option<Uuid>,
    approved_by: Option<Uuid>,
    applied_run_id: Option<Uuid>,
    created_at: DateTime<Utc>,
}

const SELECT: &str = "SELECT o.id, o.employee_id, e.matricule, e.first_name || ' ' || e.last_name AS employee_name,
        o.year, o.month, o.tier, o.hours, o.note, o.status, o.created_by, o.approved_by, o.applied_run_id, o.created_at
    FROM payroll_overtime o JOIN employees e ON e.id = o.employee_id AND e.tenant_id = o.tenant_id";

#[derive(Deserialize)]
struct ListQuery {
    year: Option<i32>,
    month: Option<i32>,
    status: Option<String>,
    employee_id: Option<Uuid>,
}

async fn list(
    State(s): State<AppState>,
    auth: Auth,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<OvertimeDto>>> {
    let t = auth.require(Permission::PayrollRead)?;
    let rows = sqlx::query_as(&format!(
        "{SELECT} WHERE o.tenant_id = $1 AND ($2::int IS NULL OR o.year = $2) AND ($3::int IS NULL OR o.month = $3)
           AND ($4::text IS NULL OR o.status = $4) AND ($5::uuid IS NULL OR o.employee_id = $5)
         ORDER BY o.year DESC, o.month DESC, o.created_at DESC LIMIT 500"
    ))
    .bind(t.tenant_id)
    .bind(q.year)
    .bind(q.month)
    .bind(q.status)
    .bind(q.employee_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct NewOvertime {
    year: i32,
    month: i32,
    /// Code d'un palier du jeu de règles.
    tier: String,
    hours: Decimal,
    note: Option<String>,
}

async fn create(
    State(s): State<AppState>,
    auth: Auth,
    Path(employee_id): Path<Uuid>,
    Json(b): Json<NewOvertime>,
) -> AppResult<(StatusCode, Json<OvertimeDto>)> {
    let t = auth.require(Permission::PayrollManage)?;
    ensure(
        (2000..=2100).contains(&b.year) && (1..=12).contains(&b.month),
        "période invalide",
    )?;
    let tier = b.tier.trim().to_string();
    ensure(
        !tier.is_empty()
            && tier.len() <= 20
            && tier.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "code de palier : lettres, chiffres et _ (20 caractères maximum)",
    )?;
    ensure(
        b.hours > Decimal::ZERO && b.hours <= Decimal::from(744) && b.hours.scale() <= 2,
        "heures : strictement positives, 2 décimales et 744 h au plus",
    )?;
    let note = b
        .note
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_string);
    if let Some(n) = &note {
        ensure(n.chars().count() <= 500, "note : 500 caractères maximum")?;
    }
    let found: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM employees WHERE id = $1 AND tenant_id = $2")
            .bind(employee_id)
            .bind(t.tenant_id)
            .fetch_optional(&s.db)
            .await?;
    found.ok_or(AppError::NotFound)?;
    let frozen: Option<(Uuid,)> = sqlx::query_as(
        "SELECT r.id FROM payroll_runs r JOIN payroll_periods p ON p.id = r.period_id AND p.tenant_id = r.tenant_id
         WHERE r.tenant_id = $1 AND p.year = $2 AND p.month = $3 AND r.simulation = FALSE AND r.status IN ('validated','closed') LIMIT 1",
    )
    .bind(t.tenant_id)
    .bind(b.year)
    .bind(b.month)
    .fetch_optional(&s.db)
    .await?;
    if frozen.is_some() {
        return Err(AppError::Conflict(
            "la paie de ce mois est déjà validée ou clôturée : les heures ne peuvent plus y être ajoutées (utiliser un rappel de salaire dans un mois ouvert)".into(),
        ));
    }
    let id: (Uuid,) = sqlx::query_as(
        "INSERT INTO payroll_overtime (tenant_id, employee_id, year, month, tier, hours, note, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id",
    )
    .bind(t.tenant_id)
    .bind(employee_id)
    .bind(b.year)
    .bind(b.month)
    .bind(&tier)
    .bind(b.hours)
    .bind(&note)
    .bind(auth.user_id)
    .fetch_one(&s.db)
    .await?;
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "overtime.create",
        "overtime",
        Some(id.0.to_string()),
        json!({"employee_id": employee_id, "year": b.year, "month": b.month, "tier": tier, "hours": b.hours}),
    )
    .await?;
    let row = sqlx::query_as(&format!("{SELECT} WHERE o.id = $1"))
        .bind(id.0)
        .fetch_one(&s.db)
        .await?;
    crate::notify::payroll_approval_needed(
        &s,
        t.tenant_id,
        auth.user_id,
        "Heures supplémentaires",
        "/payroll/overtime",
    )
    .await;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn approve(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<OvertimeDto>> {
    let t = auth.require(Permission::PayrollManage)?;
    let mut tx = s.db.begin().await?;
    let cur: (String, Option<Uuid>) = sqlx::query_as(
        "SELECT status, created_by FROM payroll_overtime WHERE id = $1 AND tenant_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if cur.0 != "pending" {
        return Err(AppError::Conflict(
            "seule une saisie en attente peut être approuvée".into(),
        ));
    }
    // Principe des quatre yeux : le créateur n'approuve pas sa propre saisie.
    if s.config.payroll_four_eyes && cur.1 == Some(auth.user_id) {
        return Err(AppError::Forbidden);
    }
    sqlx::query("UPDATE payroll_overtime SET status = 'approved', approved_by = $3, approved_at = now() WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(t.tenant_id)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "overtime.approve",
        "overtime",
        Some(id.to_string()),
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{SELECT} WHERE o.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}

#[derive(Deserialize)]
struct CancelBody {
    reason: String,
}

async fn cancel(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<CancelBody>,
) -> AppResult<Json<OvertimeDto>> {
    let t = auth.require(Permission::PayrollManage)?;
    let reason = b.reason.trim();
    ensure(
        (5..=500).contains(&reason.chars().count()),
        "motif d'annulation : 5 à 500 caractères",
    )?;
    let mut tx = s.db.begin().await?;
    let cur: (String,) = sqlx::query_as(
        "SELECT status FROM payroll_overtime WHERE id = $1 AND tenant_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if !["pending", "approved"].contains(&cur.0.as_str()) {
        return Err(AppError::Conflict(
            "une saisie déjà appliquée à une paie ne peut pas être annulée".into(),
        ));
    }
    sqlx::query("UPDATE payroll_overtime SET status = 'cancelled', cancelled_by = $3, cancelled_at = now(), cancel_reason = $4 WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(t.tenant_id)
        .bind(auth.user_id)
        .bind(reason)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "overtime.cancel",
        "overtime",
        Some(id.to_string()),
        json!({"reason": reason}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{SELECT} WHERE o.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}
