//! Rappels de salaire et régularisations. Un rappel est payé dans le mois de sa date de paiement (assiette de ce mois,
//! sauf règle contraire du jeu de règles pour les exercices antérieurs). Les bulletins déjà validés ou clôturés ne
//! sont jamais modifiés : la correction passe par un rappel motivé, approuvé par une seconde personne, payé dans une
//! période ouverte.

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
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use mysuite_shared::permissions::Permission;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/payroll/back-pays", get(list))
        .route("/employees/{id}/back-pays", post(create))
        .route("/payroll/back-pays/{id}/approve", post(approve))
        .route("/payroll/back-pays/{id}/cancel", post(cancel))
}

/// « AAAA-MM » → premier jour du mois.
pub fn parse_month(v: &str) -> Option<NaiveDate> {
    let (y, m) = v.split_once('-')?;
    if y.len() != 4 || m.len() != 2 {
        return None;
    }
    NaiveDate::from_ymd_opt(y.parse().ok()?, m.parse().ok()?, 1)
}

fn ym(d: NaiveDate) -> i32 {
    d.year() * 12 + d.month() as i32
}

#[derive(Serialize, sqlx::FromRow)]
struct BackPayDto {
    id: Uuid,
    employee_id: Uuid,
    matricule: String,
    employee_name: String,
    label: String,
    amount: Decimal,
    origin_from: NaiveDate,
    origin_to: NaiveDate,
    payment_date: NaiveDate,
    reason: Option<String>,
    regularization_of_run_id: Option<Uuid>,
    status: String,
    created_by: Option<Uuid>,
    approved_by: Option<Uuid>,
    applied_run_id: Option<Uuid>,
    created_at: DateTime<Utc>,
}

const SELECT: &str = "SELECT b.id, b.employee_id, e.matricule, e.first_name || ' ' || e.last_name AS employee_name,
        b.label, b.amount, b.origin_from, b.origin_to, b.payment_date, b.reason, b.regularization_of_run_id,
        b.status, b.created_by, b.approved_by, b.applied_run_id, b.created_at
    FROM payroll_back_pays b JOIN employees e ON e.id = b.employee_id AND e.tenant_id = b.tenant_id";

#[derive(Deserialize)]
struct ListQuery {
    status: Option<String>,
    employee_id: Option<Uuid>,
}

async fn list(
    State(s): State<AppState>,
    auth: Auth,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<BackPayDto>>> {
    let t = auth.require(Permission::PayrollRead)?;
    let rows = sqlx::query_as(&format!(
        "{SELECT} WHERE b.tenant_id = $1 AND ($2::text IS NULL OR b.status = $2) AND ($3::uuid IS NULL OR b.employee_id = $3)
         ORDER BY b.created_at DESC LIMIT 500"
    ))
    .bind(t.tenant_id)
    .bind(q.status)
    .bind(q.employee_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct NewBackPay {
    label: String,
    amount: Decimal,
    /// « AAAA-MM »
    origin_from: String,
    origin_to: String,
    payment_date: NaiveDate,
    /// Obligatoire si la période d'origine a déjà été validée ou clôturée (régularisation).
    reason: Option<String>,
}

async fn create(
    State(s): State<AppState>,
    auth: Auth,
    Path(employee_id): Path<Uuid>,
    Json(b): Json<NewBackPay>,
) -> AppResult<(StatusCode, Json<BackPayDto>)> {
    let t = auth.require(Permission::PayrollManage)?;
    let label = b.label.trim();
    ensure(
        !label.is_empty() && label.chars().count() <= 120,
        "libellé requis (120 caractères maximum)",
    )?;
    ensure(
        b.amount > Decimal::ZERO && b.amount.scale() <= 4,
        "montant strictement positif (4 décimales maximum)",
    )?;
    let from = parse_month(&b.origin_from)
        .ok_or_else(|| AppError::Validation("période d'origine (début) : format AAAA-MM".into()))?;
    let to = parse_month(&b.origin_to)
        .ok_or_else(|| AppError::Validation("période d'origine (fin) : format AAAA-MM".into()))?;
    ensure(from <= to, "période d'origine inversée")?;
    ensure(
        ym(to) <= ym(b.payment_date),
        "la période d'origine ne peut pas être postérieure au mois de paiement",
    )?;
    let found: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM employees WHERE id = $1 AND tenant_id = $2")
            .bind(employee_id)
            .bind(t.tenant_id)
            .fetch_optional(&s.db)
            .await?;
    found.ok_or(AppError::NotFound)?;

    // Le mois de paiement ne doit pas être déjà figé.
    let frozen: Option<(Uuid,)> = sqlx::query_as(
        "SELECT r.id FROM payroll_runs r JOIN payroll_periods p ON p.id = r.period_id AND p.tenant_id = r.tenant_id
         WHERE r.tenant_id = $1 AND p.year = $2 AND p.month = $3 AND r.simulation = FALSE AND r.status IN ('validated','closed') LIMIT 1",
    )
    .bind(t.tenant_id)
    .bind(b.payment_date.year())
    .bind(b.payment_date.month() as i32)
    .fetch_optional(&s.db)
    .await?;
    if frozen.is_some() {
        return Err(AppError::Conflict(
            "la paie du mois de paiement est déjà validée ou clôturée : choisir une date de paiement dans une période ouverte".into(),
        ));
    }

    // Période d'origine déjà figée pour cet employé : régularisation, motif obligatoire.
    let origin_run: Option<(Uuid,)> = sqlx::query_as(
        "SELECT r.id FROM payroll_items i
         JOIN payroll_runs r ON r.id = i.run_id AND r.tenant_id = i.tenant_id
         JOIN payroll_periods p ON p.id = r.period_id AND p.tenant_id = r.tenant_id
         WHERE i.tenant_id = $1 AND i.employee_id = $2 AND r.simulation = FALSE AND r.status IN ('validated','closed')
           AND p.year * 12 + p.month BETWEEN $3 AND $4
         ORDER BY p.year DESC, p.month DESC LIMIT 1",
    )
    .bind(t.tenant_id)
    .bind(employee_id)
    .bind(ym(from))
    .bind(ym(to))
    .fetch_optional(&s.db)
    .await?;
    let reason = b
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .map(str::to_string);
    if let Some(r) = &reason {
        ensure(
            (5..=500).contains(&r.chars().count()),
            "motif : 5 à 500 caractères",
        )?;
    }
    if origin_run.is_some() && reason.is_none() {
        return Err(AppError::Validation(
            "la période d'origine figure déjà dans une paie validée ou clôturée : un motif de régularisation est obligatoire (le bulletin d'origine ne sera pas modifié)".into(),
        ));
    }
    let id: (Uuid,) = sqlx::query_as(
        "INSERT INTO payroll_back_pays (tenant_id, employee_id, label, amount, origin_from, origin_to, payment_date, reason, regularization_of_run_id, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) RETURNING id",
    )
    .bind(t.tenant_id)
    .bind(employee_id)
    .bind(label)
    .bind(b.amount)
    .bind(from)
    .bind(to)
    .bind(b.payment_date)
    .bind(&reason)
    .bind(origin_run.map(|r| r.0))
    .bind(auth.user_id)
    .fetch_one(&s.db)
    .await?;
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "back_pay.create",
        "back_pay",
        Some(id.0.to_string()),
        json!({
            "employee_id": employee_id, "amount": b.amount, "origin_from": b.origin_from, "origin_to": b.origin_to,
            "payment_date": b.payment_date, "regularization_of_run_id": origin_run.map(|r| r.0), "reason": reason
        }),
    )
    .await?;
    let row = sqlx::query_as(&format!("{SELECT} WHERE b.id = $1"))
        .bind(id.0)
        .fetch_one(&s.db)
        .await?;
    crate::notify::payroll_approval_needed(
        &s,
        t.tenant_id,
        auth.user_id,
        "Rappel de salaire",
        "/payroll/back-pays",
    )
    .await;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn approve(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<BackPayDto>> {
    let t = auth.require(Permission::PayrollManage)?;
    let mut tx = s.db.begin().await?;
    let cur: (String, Option<Uuid>) = sqlx::query_as(
        "SELECT status, created_by FROM payroll_back_pays WHERE id = $1 AND tenant_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if cur.0 != "pending" {
        return Err(AppError::Conflict(
            "seul un rappel en attente peut être approuvé".into(),
        ));
    }
    // Principe des quatre yeux : le créateur n'approuve pas son propre rappel.
    if s.config.payroll_four_eyes && cur.1 == Some(auth.user_id) {
        return Err(AppError::Forbidden);
    }
    sqlx::query("UPDATE payroll_back_pays SET status = 'approved', approved_by = $3, approved_at = now() WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(t.tenant_id)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "back_pay.approve",
        "back_pay",
        Some(id.to_string()),
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{SELECT} WHERE b.id = $1"))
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
) -> AppResult<Json<BackPayDto>> {
    let t = auth.require(Permission::PayrollManage)?;
    let reason = b.reason.trim();
    ensure(
        (5..=500).contains(&reason.chars().count()),
        "motif d'annulation : 5 à 500 caractères",
    )?;
    let mut tx = s.db.begin().await?;
    let cur: (String,) = sqlx::query_as(
        "SELECT status FROM payroll_back_pays WHERE id = $1 AND tenant_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if !["pending", "approved"].contains(&cur.0.as_str()) {
        return Err(AppError::Conflict(
            "un rappel déjà appliqué à une paie ne peut pas être annulé : créer une régularisation"
                .into(),
        ));
    }
    sqlx::query("UPDATE payroll_back_pays SET status = 'cancelled', cancelled_by = $3, cancelled_at = now(), cancel_reason = $4 WHERE id = $1 AND tenant_id = $2")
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
        "back_pay.cancel",
        "back_pay",
        Some(id.to_string()),
        json!({"reason": reason}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{SELECT} WHERE b.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_format_is_strict() {
        assert_eq!(parse_month("2026-03"), NaiveDate::from_ymd_opt(2026, 3, 1));
        assert!(parse_month("2026-3").is_none());
        assert!(parse_month("2026-13").is_none());
        assert!(parse_month("26-03").is_none());
    }
}
