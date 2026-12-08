//! Formation : catalogue de cours, sessions, inscriptions (demande → décision → résultat). La durée de validité d'une
//! certification est une donnée du cours (aucune règle légale supposée) ; la date d'échéance est figée à l'enregistrement
//! du résultat pour qu'une modification ultérieure du catalogue ne réécrive pas l'historique.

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
        .route("/training/courses", get(list_courses).post(create_course))
        .route("/training/courses/{id}/active", post(set_course_active))
        .route(
            "/training/sessions",
            get(list_sessions).post(create_session),
        )
        .route("/training/sessions/{id}/cancel", post(cancel_session))
        .route("/training/enrollments", get(list_enrollments).post(enroll))
        .route("/training/enrollments/{id}/decide", post(decide))
        .route("/training/enrollments/{id}/outcome", post(outcome))
        .route("/training/enrollments/{id}/cancel", post(cancel_enrollment))
}

fn has(t: &TenantCtx, p: Permission) -> bool {
    has_permission(t.role, p)
}

fn text(v: &Option<String>, max: usize, what: &str) -> AppResult<Option<String>> {
    let v = v.as_deref().map(str::trim).filter(|v| !v.is_empty());
    if let Some(v) = v {
        ensure(
            v.chars().count() <= max,
            &format!("{what} : {max} caractères maximum"),
        )?;
    }
    Ok(v.map(str::to_string))
}

// ---------- Cours ----------

#[derive(Serialize, sqlx::FromRow)]
struct CourseDto {
    id: Uuid,
    code: String,
    title: String,
    description: Option<String>,
    provider: Option<String>,
    duration_hours: Option<Decimal>,
    validity_months: Option<i32>,
    active: bool,
}

const COURSE: &str = "SELECT id, code, title, description, provider, duration_hours, validity_months, active FROM training_courses";

async fn list_courses(State(s): State<AppState>, auth: Auth) -> AppResult<Json<Vec<CourseDto>>> {
    let t = auth.tenant()?;
    ensure_any(t)?;
    Ok(Json(
        sqlx::query_as(&format!("{COURSE} WHERE tenant_id = $1 ORDER BY title"))
            .bind(t.tenant_id)
            .fetch_all(&s.db)
            .await?,
    ))
}

/// Toute personne ayant un accès formation voit le catalogue et les sessions (pas les inscriptions des autres).
fn ensure_any(t: &TenantCtx) -> AppResult<()> {
    if has(t, Permission::TrainingOwn)
        || has(t, Permission::TrainingReadAll)
        || has(t, Permission::TrainingManage)
    {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

#[derive(Deserialize)]
struct NewCourse {
    code: String,
    title: String,
    description: Option<String>,
    provider: Option<String>,
    duration_hours: Option<Decimal>,
    validity_months: Option<i32>,
}

async fn create_course(
    State(s): State<AppState>,
    auth: Auth,
    Json(b): Json<NewCourse>,
) -> AppResult<(StatusCode, Json<CourseDto>)> {
    let t = auth.require(Permission::TrainingManage)?;
    let code = b.code.trim().to_uppercase();
    ensure(
        !code.is_empty()
            && code.len() <= 30
            && code
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'),
        "code : lettres, chiffres, _ et - (30 maximum)",
    )?;
    let title = b.title.trim();
    ensure(
        !title.is_empty() && title.chars().count() <= 200,
        "intitulé : 1 à 200 caractères",
    )?;
    if let Some(h) = b.duration_hours {
        ensure(
            h > Decimal::ZERO && h < Decimal::from(100_000),
            "durée : doit être positive",
        )?;
    }
    if let Some(m) = b.validity_months {
        ensure((1..=240).contains(&m), "validité : entre 1 et 240 mois")?;
    }
    let description = text(&b.description, 2000, "description")?;
    let provider = text(&b.provider, 200, "organisme")?;
    let mut tx = s.db.begin().await?;
    let dup: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM training_courses WHERE tenant_id = $1 AND code = $2")
            .bind(t.tenant_id)
            .bind(&code)
            .fetch_optional(&mut *tx)
            .await?;
    if dup.is_some() {
        return Err(AppError::Conflict("ce code de cours existe déjà".into()));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO training_courses (tenant_id, code, title, description, provider, duration_hours, validity_months, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id",
    )
    .bind(t.tenant_id)
    .bind(&code)
    .bind(title)
    .bind(&description)
    .bind(&provider)
    .bind(b.duration_hours)
    .bind(b.validity_months)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "training.course_create",
        "training_course",
        Some(id.to_string()),
        json!({"code": code, "validity_months": b.validity_months}),
    )
    .await?;
    tx.commit().await?;
    let c = sqlx::query_as(&format!("{COURSE} WHERE id = $1"))
        .bind(id)
        .fetch_one(&s.db)
        .await?;
    Ok((StatusCode::CREATED, Json(c)))
}

#[derive(Deserialize)]
struct Active {
    active: bool,
}

async fn set_course_active(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<Active>,
) -> AppResult<Json<CourseDto>> {
    let t = auth.require(Permission::TrainingManage)?;
    let n = sqlx::query("UPDATE training_courses SET active = $3 WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(t.tenant_id)
        .bind(b.active)
        .execute(&s.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "training.course_active",
        "training_course",
        Some(id.to_string()),
        json!({"active": b.active}),
    )
    .await?;
    Ok(Json(
        sqlx::query_as(&format!("{COURSE} WHERE id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}

// ---------- Sessions ----------

#[derive(Serialize, sqlx::FromRow)]
struct SessionDto {
    id: Uuid,
    course_id: Uuid,
    course_code: String,
    course_title: String,
    starts_on: NaiveDate,
    ends_on: NaiveDate,
    location: Option<String>,
    capacity: Option<i32>,
    status: String,
    /// Places prises (inscriptions approuvées ou effectuées).
    taken: i64,
}

const SESSION: &str = "SELECT s.id, s.course_id, c.code AS course_code, c.title AS course_title, s.starts_on, s.ends_on,
        s.location, s.capacity, s.status,
        (SELECT count(*) FROM training_enrollments e WHERE e.session_id = s.id AND e.tenant_id = s.tenant_id
            AND e.status IN ('approved','attended')) AS taken
    FROM training_sessions s JOIN training_courses c ON c.id = s.course_id AND c.tenant_id = s.tenant_id";

#[derive(Deserialize)]
struct SessionQuery {
    course_id: Option<Uuid>,
}

async fn list_sessions(
    State(s): State<AppState>,
    auth: Auth,
    Query(q): Query<SessionQuery>,
) -> AppResult<Json<Vec<SessionDto>>> {
    let t = auth.tenant()?;
    ensure_any(t)?;
    Ok(Json(
        sqlx::query_as(&format!(
            "{SESSION} WHERE s.tenant_id = $1 AND ($2::uuid IS NULL OR s.course_id = $2)
             ORDER BY s.starts_on DESC LIMIT 300"
        ))
        .bind(t.tenant_id)
        .bind(q.course_id)
        .fetch_all(&s.db)
        .await?,
    ))
}

#[derive(Deserialize)]
struct NewSession {
    course_id: Uuid,
    starts_on: NaiveDate,
    ends_on: NaiveDate,
    location: Option<String>,
    capacity: Option<i32>,
}

async fn create_session(
    State(s): State<AppState>,
    auth: Auth,
    Json(b): Json<NewSession>,
) -> AppResult<(StatusCode, Json<SessionDto>)> {
    let t = auth.require(Permission::TrainingManage)?;
    ensure(b.ends_on >= b.starts_on, "la fin précède le début")?;
    if let Some(c) = b.capacity {
        ensure(c > 0, "capacité : doit être positive")?;
    }
    let location = text(&b.location, 200, "lieu")?;
    let course: Option<(bool,)> =
        sqlx::query_as("SELECT active FROM training_courses WHERE id = $1 AND tenant_id = $2")
            .bind(b.course_id)
            .bind(t.tenant_id)
            .fetch_optional(&s.db)
            .await?;
    ensure(
        course
            .ok_or_else(|| AppError::Validation("cours inconnu".into()))?
            .0,
        "cours désactivé",
    )?;
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO training_sessions (tenant_id, course_id, starts_on, ends_on, location, capacity, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id",
    )
    .bind(t.tenant_id)
    .bind(b.course_id)
    .bind(b.starts_on)
    .bind(b.ends_on)
    .bind(&location)
    .bind(b.capacity)
    .bind(auth.user_id)
    .fetch_one(&s.db)
    .await?;
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "training.session_create",
        "training_session",
        Some(id.to_string()),
        json!({"course_id": b.course_id, "starts_on": b.starts_on}),
    )
    .await?;
    let r = sqlx::query_as(&format!("{SESSION} WHERE s.id = $1"))
        .bind(id)
        .fetch_one(&s.db)
        .await?;
    Ok((StatusCode::CREATED, Json(r)))
}

async fn cancel_session(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<SessionDto>> {
    let t = auth.require(Permission::TrainingManage)?;
    let mut tx = s.db.begin().await?;
    let st: (String,) = sqlx::query_as(
        "SELECT status FROM training_sessions WHERE id = $1 AND tenant_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if st.0 == "cancelled" {
        return Err(AppError::Conflict("session déjà annulée".into()));
    }
    ensure(
        !sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM training_enrollments WHERE session_id = $1 AND tenant_id = $2 AND status IN ('attended','absent'))",
        )
        .bind(id)
        .bind(t.tenant_id)
        .fetch_one(&mut *tx)
        .await?,
        "des résultats sont déjà enregistrés : la session ne peut plus être annulée",
    )?;
    sqlx::query(
        "UPDATE training_sessions SET status = 'cancelled' WHERE id = $1 AND tenant_id = $2",
    )
    .bind(id)
    .bind(t.tenant_id)
    .execute(&mut *tx)
    .await?;
    let n = sqlx::query(
        "UPDATE training_enrollments SET status = 'cancelled' WHERE session_id = $1 AND tenant_id = $2 AND status IN ('requested','approved')",
    )
    .bind(id)
    .bind(t.tenant_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "training.session_cancel",
        "training_session",
        Some(id.to_string()),
        json!({"enrollments_cancelled": n}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{SESSION} WHERE s.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}

// ---------- Inscriptions ----------

#[derive(Serialize, sqlx::FromRow)]
struct EnrollmentDto {
    id: Uuid,
    session_id: Uuid,
    employee_id: Uuid,
    matricule: String,
    employee_name: String,
    course_code: String,
    course_title: String,
    starts_on: NaiveDate,
    ends_on: NaiveDate,
    status: String,
    decision_comment: Option<String>,
    completed_on: Option<NaiveDate>,
    valid_until: Option<NaiveDate>,
    created_at: DateTime<Utc>,
}

const ENROLL: &str = "SELECT n.id, n.session_id, n.employee_id, e.matricule, e.first_name || ' ' || e.last_name AS employee_name,
        c.code AS course_code, c.title AS course_title, s.starts_on, s.ends_on, n.status, n.decision_comment,
        n.completed_on, n.valid_until, n.created_at
    FROM training_enrollments n
    JOIN employees e ON e.id = n.employee_id AND e.tenant_id = n.tenant_id
    JOIN training_sessions s ON s.id = n.session_id AND s.tenant_id = n.tenant_id
    JOIN training_courses c ON c.id = s.course_id AND c.tenant_id = s.tenant_id";

#[derive(Deserialize)]
struct EnrollQuery {
    scope: Option<String>,
    status: Option<String>,
    /// Certifications arrivant à échéance dans ce nombre de jours (ou déjà échues).
    expiring_days: Option<i32>,
}

async fn list_enrollments(
    State(s): State<AppState>,
    auth: Auth,
    Query(q): Query<EnrollQuery>,
) -> AppResult<Json<Vec<EnrollmentDto>>> {
    let t = auth.tenant()?;
    let (all, team, mine) = match q.scope.as_deref().unwrap_or("mine") {
        "all" => {
            ensure_perm(t, Permission::TrainingReadAll)?;
            (true, false, false)
        }
        "team" => {
            ensure_perm(t, Permission::TrainingApprove)?;
            (!matches!(t.role, Role::Manager), true, false)
        }
        "mine" => {
            ensure_perm(t, Permission::TrainingOwn)?;
            (false, false, true)
        }
        _ => return Err(AppError::Validation("scope invalide".into())),
    };
    if let Some(d) = q.expiring_days {
        ensure((0..=3650).contains(&d), "expiring_days : 0 à 3650")?;
    }
    let rows = sqlx::query_as(&format!(
        "{ENROLL} WHERE n.tenant_id = $1 AND ($5::text IS NULL OR n.status = $5)
           AND ($7::int IS NULL OR (n.status = 'attended' AND n.valid_until IS NOT NULL
                AND n.valid_until <= CURRENT_DATE + $7::int))
           AND ( $2::bool OR ($3::bool AND e.manager_id = $4) OR ($6::bool AND n.employee_id = $4) )
         ORDER BY s.starts_on DESC, n.created_at DESC LIMIT 500"
    ))
    .bind(t.tenant_id)
    .bind(all)
    .bind(team)
    .bind(t.employee_id)
    .bind(&q.status)
    .bind(mine)
    .bind(q.expiring_days)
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

#[derive(Deserialize)]
struct Enroll {
    session_id: Uuid,
    /// Absent : soi-même. Inscrire quelqu'un d'autre exige la gestion de la formation (la décision reste distincte).
    employee_id: Option<Uuid>,
}

async fn enroll(
    State(s): State<AppState>,
    auth: Auth,
    Json(b): Json<Enroll>,
) -> AppResult<(StatusCode, Json<EnrollmentDto>)> {
    let t = auth.tenant()?;
    let employee = match b.employee_id {
        Some(e) if Some(e) != t.employee_id => {
            ensure_perm(t, Permission::TrainingManage)?;
            e
        }
        _ => {
            ensure_perm(t, Permission::TrainingOwn)?;
            t.employee_id.ok_or_else(|| {
                AppError::Validation("votre compte n'est pas lié à une fiche employé".into())
            })?
        }
    };
    let mut tx = s.db.begin().await?;
    let sess: (String, bool, bool) = sqlx::query_as(
        "SELECT s.status, c.active, s.starts_on >= CURRENT_DATE FROM training_sessions s
         JOIN training_courses c ON c.id = s.course_id AND c.tenant_id = s.tenant_id
         WHERE s.id = $1 AND s.tenant_id = $2",
    )
    .bind(b.session_id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::Validation("session inconnue".into()))?;
    ensure(sess.0 == "scheduled", "session annulée")?;
    ensure(sess.1, "cours désactivé")?;
    ensure(sess.2, "la session a déjà commencé")?;
    let emp: Option<(String,)> =
        sqlx::query_as("SELECT status FROM employees WHERE id = $1 AND tenant_id = $2")
            .bind(employee)
            .bind(t.tenant_id)
            .fetch_optional(&mut *tx)
            .await?;
    ensure(
        matches!(
            emp.ok_or_else(|| AppError::Validation("employé inconnu".into()))?
                .0
                .as_str(),
            "active" | "on_leave"
        ),
        "employé inactif",
    )?;
    let existing: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, status FROM training_enrollments WHERE session_id = $1 AND employee_id = $2 AND tenant_id = $3 FOR UPDATE",
    )
    .bind(b.session_id)
    .bind(employee)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?;
    if existing.is_some() {
        return Err(AppError::Conflict(
            "une inscription existe déjà pour cette session".into(),
        ));
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO training_enrollments (tenant_id, session_id, employee_id, requested_by) VALUES ($1,$2,$3,$4) RETURNING id",
    )
    .bind(t.tenant_id)
    .bind(b.session_id)
    .bind(employee)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "training.enroll",
        "training_enrollment",
        Some(id.to_string()),
        json!({"session_id": b.session_id, "employee_id": employee}),
    )
    .await?;
    tx.commit().await?;
    crate::notify::training_requested(&s, t.tenant_id, auth.user_id, id).await;
    let r = sqlx::query_as(&format!("{ENROLL} WHERE n.id = $1"))
        .bind(id)
        .fetch_one(&s.db)
        .await?;
    Ok((StatusCode::CREATED, Json(r)))
}

#[derive(Deserialize)]
struct Decide {
    approve: bool,
    comment: Option<String>,
}

async fn decide(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<Decide>,
) -> AppResult<Json<EnrollmentDto>> {
    let t = auth.require(Permission::TrainingApprove)?;
    let comment = text(&b.comment, 500, "commentaire")?;
    if !b.approve {
        ensure(comment.is_some(), "un refus doit être motivé")?;
    }
    let mut tx = s.db.begin().await?;
    let r: (Uuid, Uuid, String, Option<Uuid>) = sqlx::query_as(
        "SELECT n.employee_id, n.session_id, n.status, e.manager_id FROM training_enrollments n
         JOIN employees e ON e.id = n.employee_id AND e.tenant_id = n.tenant_id
         WHERE n.id = $1 AND n.tenant_id = $2 FOR UPDATE OF n",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if matches!(t.role, Role::Manager) && r.3 != t.employee_id {
        return Err(AppError::Forbidden);
    }
    if t.employee_id == Some(r.0) {
        return Err(AppError::Forbidden);
    }
    if r.2 != "requested" {
        return Err(AppError::Conflict(
            "l'inscription n'est plus en attente de décision".into(),
        ));
    }
    if b.approve {
        // Verrou de session : deux approbations simultanées ne dépassent pas la capacité.
        let sess: (Option<i32>, String) = sqlx::query_as(
            "SELECT capacity, status FROM training_sessions WHERE id = $1 AND tenant_id = $2 FOR UPDATE",
        )
        .bind(r.1)
        .bind(t.tenant_id)
        .fetch_one(&mut *tx)
        .await?;
        ensure(sess.1 == "scheduled", "session annulée")?;
        if let Some(cap) = sess.0 {
            let (taken,): (i64,) = sqlx::query_as(
                "SELECT count(*) FROM training_enrollments WHERE session_id = $1 AND tenant_id = $2 AND status IN ('approved','attended')",
            )
            .bind(r.1)
            .bind(t.tenant_id)
            .fetch_one(&mut *tx)
            .await?;
            if taken >= i64::from(cap) {
                return Err(AppError::Conflict("session complète".into()));
            }
        }
    }
    sqlx::query("UPDATE training_enrollments SET status = $3, decided_by = $4, decided_at = now(), decision_comment = $5 WHERE id = $1 AND tenant_id = $2")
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
            "training.approve"
        } else {
            "training.reject"
        },
        "training_enrollment",
        Some(id.to_string()),
        json!({"comment": comment}),
    )
    .await?;
    tx.commit().await?;
    crate::notify::training_decided(&s, t.tenant_id, auth.user_id, id, b.approve).await;
    Ok(Json(
        sqlx::query_as(&format!("{ENROLL} WHERE n.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}

#[derive(Deserialize)]
struct Outcome {
    attended: bool,
}

async fn outcome(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<Outcome>,
) -> AppResult<Json<EnrollmentDto>> {
    let t = auth.require(Permission::TrainingManage)?;
    let mut tx = s.db.begin().await?;
    let r: (String, bool) = sqlx::query_as(
        "SELECT n.status, s.starts_on <= CURRENT_DATE FROM training_enrollments n
         JOIN training_sessions s ON s.id = n.session_id AND s.tenant_id = n.tenant_id
         WHERE n.id = $1 AND n.tenant_id = $2 FOR UPDATE OF n",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if r.0 != "approved" {
        return Err(AppError::Conflict(
            "seule une inscription approuvée peut recevoir un résultat".into(),
        ));
    }
    ensure(r.1, "la session n'a pas encore commencé")?;
    if b.attended {
        // Échéance figée ici : fin de session + validité du cours (nulle si le cours n'en définit pas).
        sqlx::query(
            "UPDATE training_enrollments n SET status = 'attended', completed_on = s.ends_on,
                    valid_until = CASE WHEN c.validity_months IS NULL THEN NULL
                                       ELSE (s.ends_on + make_interval(months => c.validity_months))::date END
             FROM training_sessions s JOIN training_courses c ON c.id = s.course_id AND c.tenant_id = s.tenant_id
             WHERE n.id = $1 AND n.tenant_id = $2 AND s.id = n.session_id AND s.tenant_id = n.tenant_id",
        )
        .bind(id)
        .bind(t.tenant_id)
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query(
            "UPDATE training_enrollments SET status = 'absent' WHERE id = $1 AND tenant_id = $2",
        )
        .bind(id)
        .bind(t.tenant_id)
        .execute(&mut *tx)
        .await?;
    }
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "training.outcome",
        "training_enrollment",
        Some(id.to_string()),
        json!({"attended": b.attended}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{ENROLL} WHERE n.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}

async fn cancel_enrollment(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<EnrollmentDto>> {
    let t = auth.tenant()?;
    let mut tx = s.db.begin().await?;
    let r: (Uuid, String) = sqlx::query_as(
        "SELECT employee_id, status FROM training_enrollments WHERE id = $1 AND tenant_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    let own = t.employee_id == Some(r.0);
    if !(own && has(t, Permission::TrainingOwn) || has(t, Permission::TrainingManage)) {
        return Err(AppError::Forbidden);
    }
    if !matches!(r.1.as_str(), "requested" | "approved") {
        return Err(AppError::Conflict(
            "cette inscription ne peut plus être annulée".into(),
        ));
    }
    sqlx::query(
        "UPDATE training_enrollments SET status = 'cancelled' WHERE id = $1 AND tenant_id = $2",
    )
    .bind(id)
    .bind(t.tenant_id)
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "training.enrollment_cancel",
        "training_enrollment",
        Some(id.to_string()),
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{ENROLL} WHERE n.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}
