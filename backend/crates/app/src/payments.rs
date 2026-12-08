//! Coordonnées de paiement des employés et export des ordres de paiement d'une paie validée ou clôturée.
//! Le format de sortie est un CSV générique : aucun format bancaire propriétaire n'est supposé.

use crate::{
    audit,
    auth::Auth,
    error::{AppError, AppResult},
    payment_templates::{ExportConfig, render_export},
    state::AppState,
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use chrono::NaiveDate;
use mysuite_shared::permissions::Permission;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/employees/{id}/payment-details",
            get(list_details).post(add_details),
        )
        .route("/payroll/runs/{id}/payments", get(payments))
        .route("/payroll/runs/{id}/payments.csv", get(payments_csv))
}

/// Ne garde que les 4 derniers caractères : l'écran et les listes ne montrent jamais le compte complet.
pub fn mask(account: &str) -> String {
    let chars: Vec<char> = account.chars().filter(|c| !c.is_whitespace()).collect();
    let tail: String = chars[chars.len().saturating_sub(4)..].iter().collect();
    format!("••••{tail}")
}

/// Compte tel qu'écrit dans le CSV : sans espaces ni « + » initial (Excel lirait « +243… » comme une formule).
pub fn export_account(account: &str) -> String {
    account
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .trim_start_matches('+')
        .to_string()
}

/// Règles communes à la saisie et à l'import des coordonnées de paiement.
pub fn validate_details(
    method: &str,
    provider: Option<&str>,
    account: Option<&str>,
) -> Result<(), String> {
    if !["bank", "mobile_money", "cash"].contains(&method) {
        return Err("mode de paiement invalide".into());
    }
    let account = account.filter(|a| !a.is_empty());
    let provider = provider.filter(|p| !p.is_empty());
    if method == "cash" {
        if account.is_some() {
            return Err("le paiement en espèces n'a pas de compte".into());
        }
        return Ok(());
    }
    let a = account.ok_or("compte ou numéro requis")?;
    if !((3..=40).contains(&a.chars().count())
        && a.chars()
            .all(|c| c.is_ascii_alphanumeric() || " +-".contains(c)))
    {
        return Err(
            "compte invalide (3 à 40 caractères : lettres, chiffres, espaces, + et -)".into(),
        );
    }
    if provider.is_none() {
        return Err("banque ou opérateur requis".into());
    }
    Ok(())
}

#[derive(sqlx::FromRow)]
struct DetailRow {
    id: Uuid,
    method: String,
    provider: Option<String>,
    account: Option<String>,
    holder_name: Option<String>,
    effective_from: NaiveDate,
}

#[derive(Serialize)]
struct DetailDto {
    id: Uuid,
    method: String,
    provider: Option<String>,
    account_masked: Option<String>,
    holder_name: Option<String>,
    effective_from: NaiveDate,
}

impl From<DetailRow> for DetailDto {
    fn from(r: DetailRow) -> Self {
        Self {
            id: r.id,
            method: r.method,
            provider: r.provider,
            account_masked: r.account.as_deref().map(mask),
            holder_name: r.holder_name,
            effective_from: r.effective_from,
        }
    }
}

async fn employee_in_tenant(s: &AppState, tenant: Uuid, id: Uuid) -> AppResult<()> {
    let f: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM employees WHERE id = $1 AND tenant_id = $2")
            .bind(id)
            .bind(tenant)
            .fetch_optional(&s.db)
            .await?;
    f.map(|_| ()).ok_or(AppError::NotFound)
}

async fn list_details(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Vec<DetailDto>>> {
    let t = auth.require(Permission::CompensationRead)?;
    employee_in_tenant(&s, t.tenant_id, id).await?;
    let rows: Vec<DetailRow> = sqlx::query_as(
        "SELECT id, method, provider, account, holder_name, effective_from FROM employee_payment_details
         WHERE employee_id = $1 AND tenant_id = $2 ORDER BY effective_from DESC",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

#[derive(Deserialize)]
struct DetailsBody {
    method: String,
    provider: Option<String>,
    account: Option<String>,
    holder_name: Option<String>,
    effective_from: NaiveDate,
}

fn clean(v: &Option<String>) -> Option<String> {
    v.as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

async fn add_details(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<DetailsBody>,
) -> AppResult<(StatusCode, Json<DetailDto>)> {
    let t = auth.require(Permission::CompensationManage)?;
    employee_in_tenant(&s, t.tenant_id, id).await?;
    let (provider, account, holder) =
        (clean(&b.provider), clean(&b.account), clean(&b.holder_name));
    validate_details(&b.method, provider.as_deref(), account.as_deref())
        .map_err(AppError::Validation)?;
    let row: DetailRow = sqlx::query_as(
        "INSERT INTO employee_payment_details (tenant_id, employee_id, method, provider, account, holder_name, effective_from, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
         ON CONFLICT (employee_id, effective_from) DO UPDATE
           SET method = EXCLUDED.method, provider = EXCLUDED.provider, account = EXCLUDED.account,
               holder_name = EXCLUDED.holder_name, created_by = EXCLUDED.created_by
         RETURNING id, method, provider, account, holder_name, effective_from",
    )
    .bind(t.tenant_id)
    .bind(id)
    .bind(&b.method)
    .bind(&provider)
    .bind(&account)
    .bind(&holder)
    .bind(b.effective_from)
    .bind(auth.user_id)
    .fetch_one(&s.db)
    .await?;
    // Le numéro de compte n'entre jamais dans le journal d'audit.
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "employee.payment_details",
        "employee",
        Some(id.to_string()),
        json!({"method": b.method, "effective_from": b.effective_from}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(row.into())))
}

#[derive(sqlx::FromRow)]
pub struct PayRow {
    pub employee_id: Uuid,
    pub matricule: String,
    pub employee_name: String,
    pub net: Decimal,
    pub method: Option<String>,
    pub provider: Option<String>,
    pub account: Option<String>,
    pub holder_name: Option<String>,
}

pub struct Orders {
    pub currency: String,
    pub period: String,
    pub rows: Vec<PayRow>,
}

async fn load(s: &AppState, tenant: Uuid, run: Uuid) -> AppResult<Orders> {
    let head: (String, bool, String, String) = sqlx::query_as(
        "SELECT r.status, r.simulation, t.currency, to_char(make_date(p.year, p.month, 1), 'YYYY-MM')
         FROM payroll_runs r JOIN tenants t ON t.id = r.tenant_id
         JOIN payroll_periods p ON p.id = r.period_id AND p.tenant_id = r.tenant_id
         WHERE r.id = $1 AND r.tenant_id = $2",
    )
    .bind(run)
    .bind(tenant)
    .fetch_optional(&s.db)
    .await?
    .ok_or(AppError::NotFound)?;
    if head.1 || !["validated", "closed"].contains(&head.0.as_str()) {
        return Err(AppError::Conflict(
            "les paiements ne peuvent être préparés que pour une paie validée ou clôturée, hors simulation".into(),
        ));
    }
    let rows = sqlx::query_as(
        "SELECT i.employee_id, e.matricule, e.first_name || ' ' || e.last_name AS employee_name, i.net,
                d.method, d.provider, d.account, d.holder_name
         FROM payroll_items i
         JOIN employees e ON e.id = i.employee_id AND e.tenant_id = i.tenant_id
         JOIN payroll_runs r ON r.id = i.run_id AND r.tenant_id = i.tenant_id
         JOIN payroll_periods p ON p.id = r.period_id AND p.tenant_id = r.tenant_id
         LEFT JOIN LATERAL (
             SELECT method, provider, account, holder_name FROM employee_payment_details x
             WHERE x.employee_id = i.employee_id AND x.tenant_id = i.tenant_id AND x.effective_from <= (make_date(p.year, p.month, 1) + interval '1 month - 1 day')::date
             ORDER BY x.effective_from DESC LIMIT 1) d ON TRUE
         WHERE i.run_id = $1 AND i.tenant_id = $2 AND i.net > 0
         ORDER BY e.matricule",
    )
    .bind(run)
    .bind(tenant)
    .fetch_all(&s.db)
    .await?;
    Ok(Orders {
        currency: head.2,
        period: head.3,
        rows,
    })
}

#[derive(Serialize)]
struct OrderDto {
    employee_id: Uuid,
    matricule: String,
    employee_name: String,
    net: Decimal,
    method: Option<String>,
    provider: Option<String>,
    account_masked: Option<String>,
}

#[derive(Serialize)]
struct PaymentsDto {
    currency: String,
    total: Decimal,
    ready: Vec<OrderDto>,
    /// Employés à payer pour lesquels aucune coordonnée de paiement n'est enregistrée.
    missing: Vec<OrderDto>,
}

async fn payments(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<PaymentsDto>> {
    let t = auth.require(Permission::PayrollManage)?;
    let o = load(&s, t.tenant_id, id).await?;
    let mut dto = PaymentsDto {
        currency: o.currency,
        total: o.rows.iter().map(|r| r.net).sum(),
        ready: vec![],
        missing: vec![],
    };
    for r in o.rows {
        let missing = r.method.is_none();
        let item = OrderDto {
            employee_id: r.employee_id,
            matricule: r.matricule,
            employee_name: r.employee_name,
            net: r.net,
            method: r.method,
            provider: r.provider,
            account_masked: r.account.as_deref().map(mask),
        };
        if missing {
            dto.missing.push(item)
        } else {
            dto.ready.push(item)
        }
    }
    Ok(Json(dto))
}

#[derive(Deserialize)]
struct CsvQuery {
    template_id: Option<Uuid>,
}

async fn payments_csv(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<CsvQuery>,
) -> AppResult<impl IntoResponse> {
    let t = auth.require(Permission::PayrollManage)?;
    let o = load(&s, t.tenant_id, id).await?;
    let (name, cfg) = match q.template_id {
        Some(tid) => crate::payment_templates::load_export(&s, t.tenant_id, tid).await?,
        None => ("générique".to_string(), ExportConfig::generic()),
    };
    let r = render_export(&cfg, &name, &o);
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "payroll.payments_export",
        "payroll_run",
        Some(id.to_string()),
        json!({
            "template": name, "orders": r.orders, "total": r.total,
            "without_details": r.skipped_no_details, "excluded_by_template": r.skipped_by_method
        }),
    )
    .await?;
    let ct = if r.file_name.ends_with(".txt") {
        "text/plain; charset=utf-8"
    } else {
        "text/csv; charset=utf-8"
    };
    Ok((
        [
            (header::CONTENT_TYPE, ct.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}\"", r.file_name),
            ),
        ],
        r.text,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masking_keeps_only_the_last_four() {
        assert_eq!(mask("CD12 3456 7890"), "••••7890");
        assert_eq!(mask("12"), "••••12");
        assert!(!mask("123456789").contains("12345"));
    }

    #[test]
    fn export_removes_formula_prefix_and_spaces() {
        assert_eq!(export_account("+243 81 234 5678"), "243812345678");
        assert_eq!(export_account("CD12 34"), "CD1234");
    }
}
