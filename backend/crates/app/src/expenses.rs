//! Notes de frais : catégories paramétrables (plafond et justificatif facultatifs, aucun défaut supposé), soumission
//! par l'employé, approbation par un responsable (ses subordonnés) ou les RH — jamais par soi-même —, puis
//! remboursement enregistré. Les lignes et le montant sont immuables après soumission.

use crate::{
    audit,
    auth::{Auth, TenantCtx},
    error::{AppError, AppResult, ensure},
    state::AppState,
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use mysuite_shared::permissions::{Permission, Role, has_permission};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/expenses/categories",
            get(list_categories).post(create_category),
        )
        .route("/expenses/categories/{id}/active", post(set_active))
        .route("/expenses/claims", get(list_claims).post(create_claim))
        .route("/expenses/claims/{id}", get(claim_detail))
        .route("/expenses/claims/{id}/decision", post(decide))
        .route("/expenses/claims/{id}/cancel", post(cancel))
        .route("/expenses/claims/{id}/pay", post(pay))
}

fn has(t: &TenantCtx, p: Permission) -> bool {
    has_permission(t.role, p)
}

// ---------- Catégories ----------

#[derive(Serialize, sqlx::FromRow)]
struct CategoryDto {
    id: Uuid,
    code: String,
    label: String,
    max_amount: Option<Decimal>,
    receipt_required: bool,
    active: bool,
}

async fn list_categories(
    State(s): State<AppState>,
    auth: Auth,
) -> AppResult<Json<Vec<CategoryDto>>> {
    let t = auth.tenant()?;
    if !(has(t, Permission::ExpenseOwn) || has(t, Permission::ExpenseReadAll)) {
        return Err(AppError::Forbidden);
    }
    let rows = sqlx::query_as(
        "SELECT id, code, label, max_amount, receipt_required, active FROM expense_categories WHERE tenant_id = $1 ORDER BY label",
    )
    .bind(t.tenant_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct NewCategory {
    code: String,
    label: String,
    /// Plafond par ligne : facultatif, défini par la société (aucune valeur supposée).
    max_amount: Option<Decimal>,
    #[serde(default)]
    receipt_required: bool,
}

async fn create_category(
    State(s): State<AppState>,
    auth: Auth,
    Json(b): Json<NewCategory>,
) -> AppResult<(StatusCode, Json<CategoryDto>)> {
    let t = auth.require(Permission::ExpenseCategoriesManage)?;
    let code = b.code.trim().to_uppercase();
    ensure(
        !code.is_empty()
            && code.len() <= 20
            && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "code : lettres, chiffres et _ (20 caractères maximum)",
    )?;
    let label = b.label.trim().to_string();
    ensure(
        (1..=80).contains(&label.chars().count()),
        "libellé : 1 à 80 caractères",
    )?;
    if let Some(m) = b.max_amount {
        ensure(
            m > Decimal::ZERO && m.scale() <= 2,
            "plafond : strictement positif, 2 décimales au plus",
        )?;
    }
    let row: CategoryDto = sqlx::query_as(
        "INSERT INTO expense_categories (tenant_id, code, label, max_amount, receipt_required) VALUES ($1,$2,$3,$4,$5)
         RETURNING id, code, label, max_amount, receipt_required, active",
    )
    .bind(t.tenant_id)
    .bind(&code)
    .bind(&label)
    .bind(b.max_amount)
    .bind(b.receipt_required)
    .fetch_one(&s.db)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            AppError::Conflict("ce code de catégorie existe déjà".into())
        }
        e => e.into(),
    })?;
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "expense_category.create",
        "expense_category",
        Some(row.id.to_string()),
        json!({"code": code, "max_amount": b.max_amount, "receipt_required": b.receipt_required}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[derive(Deserialize)]
struct ActiveBody {
    active: bool,
}

async fn set_active(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<ActiveBody>,
) -> AppResult<Json<CategoryDto>> {
    let t = auth.require(Permission::ExpenseCategoriesManage)?;
    let row: CategoryDto = sqlx::query_as(
        "UPDATE expense_categories SET active = $3 WHERE id = $1 AND tenant_id = $2
         RETURNING id, code, label, max_amount, receipt_required, active",
    )
    .bind(id)
    .bind(t.tenant_id)
    .bind(b.active)
    .fetch_optional(&s.db)
    .await?
    .ok_or(AppError::NotFound)?;
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "expense_category.set_active",
        "expense_category",
        Some(id.to_string()),
        json!({"active": b.active}),
    )
    .await?;
    Ok(Json(row))
}

// ---------- Notes ----------

#[derive(Serialize, sqlx::FromRow)]
struct ClaimDto {
    id: Uuid,
    employee_id: Uuid,
    matricule: String,
    employee_name: String,
    title: String,
    currency: String,
    total: Decimal,
    status: String,
    created_at: DateTime<Utc>,
    decided_at: Option<DateTime<Utc>>,
    decision_comment: Option<String>,
    paid_at: Option<DateTime<Utc>>,
    payment_reference: Option<String>,
}

const SELECT: &str = "SELECT c.id, c.employee_id, e.matricule, e.first_name || ' ' || e.last_name AS employee_name,
        c.title, c.currency, c.total, c.status, c.created_at, c.decided_at, c.decision_comment, c.paid_at, c.payment_reference
    FROM expense_claims c JOIN employees e ON e.id = c.employee_id AND e.tenant_id = c.tenant_id";

#[derive(Serialize, sqlx::FromRow)]
struct LineDto {
    id: Uuid,
    spent_on: NaiveDate,
    category_code: String,
    category_label: String,
    description: String,
    amount: Decimal,
    receipt_ref: Option<String>,
}

#[derive(Serialize)]
struct ClaimDetail {
    claim: ClaimDto,
    lines: Vec<LineDto>,
}

#[derive(Deserialize)]
struct ListQuery {
    scope: Option<String>,
    status: Option<String>,
}

async fn list_claims(
    State(s): State<AppState>,
    auth: Auth,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<ClaimDto>>> {
    let t = auth.tenant()?;
    let (all, team, mine) = match q.scope.as_deref().unwrap_or("mine") {
        "all" => {
            ensure_perm(t, Permission::ExpenseReadAll)?;
            (true, false, false)
        }
        "team" => {
            ensure_perm(t, Permission::ExpenseApprove)?;
            (!matches!(t.role, Role::Manager), true, false)
        }
        "mine" => {
            ensure_perm(t, Permission::ExpenseOwn)?;
            (false, false, true)
        }
        _ => return Err(AppError::Validation("scope invalide".into())),
    };
    let rows = sqlx::query_as(&format!(
        "{SELECT} WHERE c.tenant_id = $1 AND ($5::text IS NULL OR c.status = $5)
           AND ( $2::bool OR ($3::bool AND e.manager_id = $4) OR ($6::bool AND c.employee_id = $4) )
         ORDER BY c.created_at DESC LIMIT 300"
    ))
    .bind(t.tenant_id)
    .bind(all)
    .bind(team)
    .bind(t.employee_id)
    .bind(&q.status)
    .bind(mine)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

fn ensure_perm(t: &TenantCtx, p: Permission) -> AppResult<()> {
    if has(t, p) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// Accès à une note : la sienne, celle d'un subordonné direct (responsable), ou toute note (RH, paie, audit).
fn can_view(t: &TenantCtx, owner: Uuid, manager_of_owner: Option<Uuid>) -> bool {
    has(t, Permission::ExpenseReadAll)
        || t.employee_id == Some(owner)
        || (has(t, Permission::ExpenseApprove)
            && (!matches!(t.role, Role::Manager)
                || (t.employee_id.is_some() && manager_of_owner == t.employee_id)))
}

async fn claim_detail(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<ClaimDetail>> {
    let t = auth.tenant()?;
    let claim: ClaimDto = sqlx::query_as(&format!("{SELECT} WHERE c.id = $1 AND c.tenant_id = $2"))
        .bind(id)
        .bind(t.tenant_id)
        .fetch_optional(&s.db)
        .await?
        .ok_or(AppError::NotFound)?;
    let (mgr,): (Option<Uuid>,) =
        sqlx::query_as("SELECT manager_id FROM employees WHERE id = $1 AND tenant_id = $2")
            .bind(claim.employee_id)
            .bind(t.tenant_id)
            .fetch_one(&s.db)
            .await?;
    if !can_view(t, claim.employee_id, mgr) {
        return Err(AppError::NotFound);
    }
    let lines = sqlx::query_as(
        "SELECT l.id, l.spent_on, k.code AS category_code, k.label AS category_label, l.description, l.amount, l.receipt_ref
         FROM expense_lines l JOIN expense_categories k ON k.id = l.category_id AND k.tenant_id = l.tenant_id
         WHERE l.claim_id = $1 AND l.tenant_id = $2 ORDER BY l.spent_on, l.description",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(ClaimDetail { claim, lines }))
}

#[derive(Deserialize)]
struct NewLine {
    spent_on: NaiveDate,
    category_id: Uuid,
    description: String,
    amount: Decimal,
    receipt_ref: Option<String>,
}

#[derive(Deserialize)]
struct NewClaim {
    title: String,
    /// Devise ISO 4217 (3 lettres) ; aucune conversion n'est faite.
    currency: String,
    lines: Vec<NewLine>,
}

async fn create_claim(
    State(s): State<AppState>,
    auth: Auth,
    Json(b): Json<NewClaim>,
) -> AppResult<(StatusCode, Json<ClaimDetail>)> {
    let t = auth.require(Permission::ExpenseOwn)?;
    let eid = t
        .employee_id
        .ok_or_else(|| AppError::Validation("aucun dossier employé lié à votre compte".into()))?;
    let title = b.title.trim().to_string();
    ensure(
        (1..=120).contains(&title.chars().count()),
        "titre : 1 à 120 caractères",
    )?;
    let currency = b.currency.trim().to_uppercase();
    ensure(
        currency.len() == 3 && currency.chars().all(|c| c.is_ascii_uppercase()),
        "devise : code ISO de 3 lettres",
    )?;
    ensure(!b.lines.is_empty() && b.lines.len() <= 50, "1 à 50 lignes")?;
    let today = Utc::now().date_naive();
    let mut total = Decimal::ZERO;
    let mut tx = s.db.begin().await?;
    let mut cats = std::collections::HashMap::new();
    for l in &b.lines {
        ensure(
            l.amount > Decimal::ZERO && l.amount.scale() <= 2,
            "montant d'une ligne : strictement positif, 2 décimales au plus",
        )?;
        ensure(
            (1..=200).contains(&l.description.trim().chars().count()),
            "description : 1 à 200 caractères",
        )?;
        ensure(
            l.spent_on <= today,
            "une dépense ne peut pas être datée du futur",
        )?;
        if let Some(r) = &l.receipt_ref {
            ensure(
                r.chars().count() <= 120,
                "référence du justificatif : 120 caractères maximum",
            )?;
        }
        if let std::collections::hash_map::Entry::Vacant(v) = cats.entry(l.category_id) {
            let c: Option<(String, Option<Decimal>, bool, bool)> = sqlx::query_as(
                "SELECT label, max_amount, receipt_required, active FROM expense_categories WHERE id = $1 AND tenant_id = $2",
            )
            .bind(l.category_id)
            .bind(t.tenant_id)
            .fetch_optional(&mut *tx)
            .await?;
            v.insert(c.ok_or_else(|| AppError::Validation("catégorie inconnue".into()))?);
        }
        let (label, max, receipt_required, active) = &cats[&l.category_id];
        ensure(*active, &format!("catégorie « {label} » désactivée"))?;
        if let Some(m) = max {
            ensure(
                l.amount <= *m,
                &format!("« {label} » : plafond par ligne de {m} dépassé"),
            )?;
        }
        if *receipt_required {
            ensure(
                l.receipt_ref
                    .as_deref()
                    .is_some_and(|r| !r.trim().is_empty()),
                &format!("« {label} » : référence du justificatif obligatoire"),
            )?;
        }
        total += l.amount;
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO expense_claims (tenant_id, employee_id, title, currency, total, created_by) VALUES ($1,$2,$3,$4,$5,$6) RETURNING id",
    )
    .bind(t.tenant_id)
    .bind(eid)
    .bind(&title)
    .bind(&currency)
    .bind(total)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    for l in &b.lines {
        sqlx::query(
            "INSERT INTO expense_lines (tenant_id, claim_id, category_id, spent_on, description, amount, receipt_ref) VALUES ($1,$2,$3,$4,$5,$6,$7)",
        )
        .bind(t.tenant_id)
        .bind(id)
        .bind(l.category_id)
        .bind(l.spent_on)
        .bind(l.description.trim())
        .bind(l.amount)
        .bind(l.receipt_ref.as_deref().map(str::trim).filter(|r| !r.is_empty()))
        .execute(&mut *tx)
        .await?;
    }
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "expense.submit",
        "expense_claim",
        Some(id.to_string()),
        json!({"total": total, "currency": currency, "lines": b.lines.len()}),
    )
    .await?;
    tx.commit().await?;
    crate::notify::expense_submitted(&s, t.tenant_id, auth.user_id, id).await;
    let d = claim_detail(State(s), auth, Path(id)).await?;
    Ok((StatusCode::CREATED, d))
}

#[derive(Deserialize)]
struct Decision {
    approve: bool,
    comment: Option<String>,
}

async fn decide(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<Decision>,
) -> AppResult<Json<ClaimDto>> {
    let t = auth.require(Permission::ExpenseApprove)?;
    let comment = b
        .comment
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(str::to_string);
    if let Some(c) = &comment {
        ensure(
            c.chars().count() <= 500,
            "commentaire : 500 caractères maximum",
        )?;
    }
    if !b.approve {
        ensure(comment.is_some(), "un refus doit être motivé")?;
    }
    let mut tx = s.db.begin().await?;
    let r: (Uuid, String, Option<Uuid>) = sqlx::query_as(
        "SELECT c.employee_id, c.status, e.manager_id FROM expense_claims c
         JOIN employees e ON e.id = c.employee_id AND e.tenant_id = c.tenant_id
         WHERE c.id = $1 AND c.tenant_id = $2 FOR UPDATE OF c",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if matches!(t.role, Role::Manager) && r.2 != t.employee_id {
        return Err(AppError::Forbidden);
    }
    if t.employee_id == Some(r.0) {
        return Err(AppError::Forbidden);
    }
    if r.1 != "submitted" {
        return Err(AppError::Conflict(
            "la note n'est plus en attente de décision".into(),
        ));
    }
    sqlx::query("UPDATE expense_claims SET status = $3, decided_by = $4, decided_at = now(), decision_comment = $5 WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(t.tenant_id)
        .bind(if b.approve { "approved" } else { "rejected" })
        .bind(auth.user_id)
        .bind(&comment)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        if b.approve {
            "expense.approve"
        } else {
            "expense.reject"
        },
        "expense_claim",
        Some(id.to_string()),
        json!({"comment": comment}),
    )
    .await?;
    tx.commit().await?;
    crate::notify::expense_decided(&s, t.tenant_id, auth.user_id, id, b.approve).await;
    Ok(Json(
        sqlx::query_as(&format!("{SELECT} WHERE c.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}

async fn cancel(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<ClaimDto>> {
    let t = auth.require(Permission::ExpenseOwn)?;
    let mut tx = s.db.begin().await?;
    let r: (Uuid, String) = sqlx::query_as("SELECT employee_id, status FROM expense_claims WHERE id = $1 AND tenant_id = $2 FOR UPDATE")
        .bind(id)
        .bind(t.tenant_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound)?;
    if t.employee_id != Some(r.0) {
        return Err(AppError::NotFound);
    }
    if r.1 != "submitted" {
        return Err(AppError::Conflict(
            "seule une note en attente de décision peut être annulée".into(),
        ));
    }
    sqlx::query("UPDATE expense_claims SET status = 'cancelled' WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(t.tenant_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "expense.cancel",
        "expense_claim",
        Some(id.to_string()),
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{SELECT} WHERE c.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}

#[derive(Deserialize)]
struct PayBody {
    reference: String,
}

/// Enregistre le remboursement d'une note approuvée (la référence du virement ou de la caisse est conservée).
async fn pay(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<PayBody>,
) -> AppResult<Json<ClaimDto>> {
    let t = auth.require(Permission::ExpensePay)?;
    let reference = b.reference.trim();
    ensure(
        (1..=120).contains(&reference.chars().count()),
        "référence de paiement : 1 à 120 caractères",
    )?;
    let mut tx = s.db.begin().await?;
    let r: (Uuid, String) = sqlx::query_as("SELECT employee_id, status FROM expense_claims WHERE id = $1 AND tenant_id = $2 FOR UPDATE")
        .bind(id)
        .bind(t.tenant_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound)?;
    if r.1 != "approved" {
        return Err(AppError::Conflict(
            "seule une note approuvée peut être remboursée".into(),
        ));
    }
    if t.employee_id == Some(r.0) {
        return Err(AppError::Forbidden);
    }
    sqlx::query("UPDATE expense_claims SET status = 'paid', paid_by = $3, paid_at = now(), payment_reference = $4 WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(t.tenant_id)
        .bind(auth.user_id)
        .bind(reference)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "expense.pay",
        "expense_claim",
        Some(id.to_string()),
        json!({"reference": reference}),
    )
    .await?;
    tx.commit().await?;
    crate::notify::expense_paid(&s, t.tenant_id, auth.user_id, id).await;
    Ok(Json(
        sqlx::query_as(&format!("{SELECT} WHERE c.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}
