//! Avances sur salaire et prêts : échéancier fixé à la saisie (montant d'échéance choisi, sans intérêt), approbation
//! par une seconde personne, retenue `LOAN_*` sur la paie du mois de chaque échéance. Aucune limite légale n'est
//! supposée : la part maximale retenue est le paramètre `loans.max_share_of_net` du jeu de règles.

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
        .route("/payroll/loans", get(list))
        .route("/payroll/loans/{id}/installments", get(installments))
        .route("/employees/{id}/loans", post(create))
        .route("/payroll/loans/{id}/approve", post(approve))
        .route("/payroll/loans/{id}/cancel", post(cancel))
}

/// Code de la ligne de retenue d'une échéance dans le bulletin (sert aussi à retrouver les échéances incluses).
pub fn installment_code(id: Uuid) -> String {
    format!("LOAN_{}", id.simple())
}

#[derive(Serialize, sqlx::FromRow)]
struct LoanDto {
    id: Uuid,
    employee_id: Uuid,
    matricule: String,
    employee_name: String,
    kind: String,
    label: String,
    principal: Decimal,
    installment_amount: Decimal,
    installments: i32,
    first_year: i32,
    first_month: i32,
    reason: Option<String>,
    status: String,
    created_by: Option<Uuid>,
    approved_by: Option<Uuid>,
    created_at: DateTime<Utc>,
    repaid: Decimal,
    remaining: Decimal,
}

const SELECT: &str = "SELECT l.id, l.employee_id, e.matricule, e.first_name || ' ' || e.last_name AS employee_name,
        l.kind, l.label, l.principal, l.installment_amount, l.installments, l.first_year, l.first_month, l.reason,
        l.status, l.created_by, l.approved_by, l.created_at,
        COALESCE((SELECT sum(i.amount) FROM employee_loan_installments i WHERE i.loan_id = l.id AND i.status = 'applied'), 0) AS repaid,
        COALESCE((SELECT sum(i.amount) FROM employee_loan_installments i WHERE i.loan_id = l.id AND i.status = 'scheduled'), 0) AS remaining
    FROM employee_loans l JOIN employees e ON e.id = l.employee_id AND e.tenant_id = l.tenant_id";

#[derive(Deserialize)]
struct ListQuery {
    status: Option<String>,
    employee_id: Option<Uuid>,
}

async fn list(
    State(s): State<AppState>,
    auth: Auth,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<LoanDto>>> {
    let t = auth.require(Permission::PayrollRead)?;
    let rows = sqlx::query_as(&format!(
        "{SELECT} WHERE l.tenant_id = $1 AND ($2::text IS NULL OR l.status = $2) AND ($3::uuid IS NULL OR l.employee_id = $3)
         ORDER BY l.created_at DESC LIMIT 500"
    ))
    .bind(t.tenant_id)
    .bind(q.status)
    .bind(q.employee_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Serialize, sqlx::FromRow)]
struct InstallmentDto {
    id: Uuid,
    seq: i32,
    year: i32,
    month: i32,
    amount: Decimal,
    status: String,
    applied_run_id: Option<Uuid>,
}

async fn installments(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Vec<InstallmentDto>>> {
    let t = auth.require(Permission::PayrollRead)?;
    let rows = sqlx::query_as(
        "SELECT id, seq, year, month, amount, status, applied_run_id FROM employee_loan_installments
         WHERE loan_id = $1 AND tenant_id = $2 ORDER BY seq",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct NewLoan {
    kind: String,
    label: String,
    principal: Decimal,
    /// Montant retenu à chaque échéance ; la dernière échéance reçoit le solde.
    installment_amount: Decimal,
    first_year: i32,
    first_month: i32,
    reason: Option<String>,
}

async fn create(
    State(s): State<AppState>,
    auth: Auth,
    Path(employee_id): Path<Uuid>,
    Json(b): Json<NewLoan>,
) -> AppResult<(StatusCode, Json<LoanDto>)> {
    let t = auth.require(Permission::PayrollManage)?;
    ensure(
        ["advance", "loan"].contains(&b.kind.as_str()),
        "type : advance ou loan",
    )?;
    let label = b.label.trim().to_string();
    ensure(
        (1..=120).contains(&label.chars().count()),
        "libellé : 1 à 120 caractères",
    )?;
    ensure(
        b.principal > Decimal::ZERO && b.principal.scale() <= 2,
        "montant : strictement positif, 2 décimales au plus",
    )?;
    ensure(
        b.installment_amount > Decimal::ZERO
            && b.installment_amount.scale() <= 2
            && b.installment_amount <= b.principal,
        "échéance : strictement positive, 2 décimales au plus, pas supérieure au montant",
    )?;
    ensure(
        (2000..=2100).contains(&b.first_year) && (1..=12).contains(&b.first_month),
        "premier mois invalide",
    )?;
    let count = (b.principal / b.installment_amount).ceil();
    ensure(
        count <= Decimal::from(120),
        "plus de 120 échéances : augmenter le montant de l'échéance",
    )?;
    let count: i32 = count
        .try_into()
        .map_err(|_| AppError::Validation("échéancier invalide".into()))?;
    let reason = b
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .map(str::to_string);
    if let Some(r) = &reason {
        ensure(r.chars().count() <= 500, "motif : 500 caractères maximum")?;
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
    .bind(b.first_year)
    .bind(b.first_month)
    .fetch_optional(&s.db)
    .await?;
    if frozen.is_some() {
        return Err(AppError::Conflict(
            "la paie du premier mois est déjà validée ou clôturée : choisir un mois ouvert".into(),
        ));
    }
    let mut tx = s.db.begin().await?;
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO employee_loans (tenant_id, employee_id, kind, label, principal, installment_amount, installments,
            first_year, first_month, reason, created_by) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) RETURNING id",
    )
    .bind(t.tenant_id)
    .bind(employee_id)
    .bind(&b.kind)
    .bind(&label)
    .bind(b.principal)
    .bind(b.installment_amount)
    .bind(count)
    .bind(b.first_year)
    .bind(b.first_month)
    .bind(&reason)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    let mut left = b.principal;
    let (mut y, mut m) = (b.first_year, b.first_month);
    for seq in 1..=count {
        let amount = left.min(b.installment_amount);
        left -= amount;
        sqlx::query(
            "INSERT INTO employee_loan_installments (tenant_id, loan_id, seq, year, month, amount) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(t.tenant_id)
        .bind(id)
        .bind(seq)
        .bind(y)
        .bind(m)
        .bind(amount)
        .execute(&mut *tx)
        .await?;
        m += 1;
        if m > 12 {
            m = 1;
            y += 1;
        }
    }
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "loan.create",
        "loan",
        Some(id.to_string()),
        json!({"employee_id": employee_id, "kind": b.kind, "principal": b.principal, "installments": count}),
    )
    .await?;
    tx.commit().await?;
    let row = sqlx::query_as(&format!("{SELECT} WHERE l.id = $1"))
        .bind(id)
        .fetch_one(&s.db)
        .await?;
    crate::notify::payroll_approval_needed(
        &s,
        t.tenant_id,
        auth.user_id,
        "Avance ou prêt",
        "/payroll/loans",
    )
    .await;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn approve(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<LoanDto>> {
    let t = auth.require(Permission::PayrollManage)?;
    let mut tx = s.db.begin().await?;
    let cur: (String, Option<Uuid>) = sqlx::query_as(
        "SELECT status, created_by FROM employee_loans WHERE id = $1 AND tenant_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if cur.0 != "pending" {
        return Err(AppError::Conflict(
            "seule une demande en attente peut être approuvée".into(),
        ));
    }
    if s.config.payroll_four_eyes && cur.1 == Some(auth.user_id) {
        return Err(AppError::Forbidden);
    }
    sqlx::query("UPDATE employee_loans SET status = 'approved', approved_by = $3, approved_at = now() WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(t.tenant_id)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "loan.approve",
        "loan",
        Some(id.to_string()),
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{SELECT} WHERE l.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}

#[derive(Deserialize)]
struct CancelBody {
    reason: String,
}

/// Annule l'avance/le prêt : les échéances non encore retenues sont annulées, celles déjà retenues restent (historique).
async fn cancel(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<CancelBody>,
) -> AppResult<Json<LoanDto>> {
    let t = auth.require(Permission::PayrollManage)?;
    let reason = b.reason.trim();
    ensure(
        (5..=500).contains(&reason.chars().count()),
        "motif d'annulation : 5 à 500 caractères",
    )?;
    let mut tx = s.db.begin().await?;
    let cur: (String,) = sqlx::query_as(
        "SELECT status FROM employee_loans WHERE id = $1 AND tenant_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if cur.0 == "cancelled" {
        return Err(AppError::Conflict("déjà annulé".into()));
    }
    sqlx::query("UPDATE employee_loan_installments SET status = 'cancelled' WHERE loan_id = $1 AND tenant_id = $2 AND status = 'scheduled'")
        .bind(id)
        .bind(t.tenant_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE employee_loans SET status = 'cancelled', cancelled_by = $3, cancelled_at = now(), cancel_reason = $4 WHERE id = $1 AND tenant_id = $2")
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
        "loan.cancel",
        "loan",
        Some(id.to_string()),
        json!({"reason": reason}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{SELECT} WHERE l.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}
