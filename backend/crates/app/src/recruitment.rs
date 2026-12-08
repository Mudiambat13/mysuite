//! Recrutement : postes ouverts, candidats, candidatures dans un parcours d'étapes paramétrable par société,
//! évaluations, embauche (création de la fiche employé). Réservé aux rôles RH (données personnelles de candidats).
//! Historique et évaluations en ajout seul ; un candidat n'est jamais supprimé mais peut être anonymisé.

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
use chrono::{DateTime, NaiveDate, Utc};
use mysuite_shared::permissions::Permission;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/recruitment/stages", get(list_stages).post(create_stage))
        .route("/recruitment/stages/{id}", post(update_stage))
        .route(
            "/recruitment/openings",
            get(list_openings).post(create_opening),
        )
        .route(
            "/recruitment/openings/{id}/status",
            post(set_opening_status),
        )
        .route(
            "/recruitment/openings/{id}/applications",
            get(list_applications).post(create_application),
        )
        .route("/recruitment/applications/{id}", get(application_detail))
        .route(
            "/recruitment/applications/{id}/move",
            post(move_application),
        )
        .route(
            "/recruitment/applications/{id}/evaluations",
            post(add_evaluation),
        )
        .route("/recruitment/applications/{id}/hire", post(hire))
        .route("/recruitment/candidates/{id}/anonymize", post(anonymize))
}

// ---------- Étapes (parcours paramétrable) ----------

#[derive(Serialize, sqlx::FromRow, Clone)]
struct StageDto {
    id: Uuid,
    code: String,
    label: String,
    kind: String,
    position: i32,
    active: bool,
}

/// Parcours de départ, modifiable ensuite (aucune règle légale : simple confort de prise en main).
const DEFAULT_STAGES: [(&str, &str, &str); 6] = [
    ("NEW", "Nouvelle candidature", "active"),
    ("SCREEN", "Présélection", "active"),
    ("INTERVIEW", "Entretien", "active"),
    ("OFFER", "Offre", "active"),
    ("HIRED", "Embauché", "hired"),
    ("REJECTED", "Refusé", "rejected"),
];

async fn ensure_stages(s: &AppState, tenant_id: Uuid) -> AppResult<Vec<StageDto>> {
    let mut tx = s.db.begin().await?;
    sqlx::query("SELECT id FROM tenants WHERE id = $1 FOR UPDATE")
        .bind(tenant_id)
        .execute(&mut *tx)
        .await?;
    let (n,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM recruitment_stages WHERE tenant_id = $1")
            .bind(tenant_id)
            .fetch_one(&mut *tx)
            .await?;
    if n == 0 {
        for (i, (code, label, kind)) in DEFAULT_STAGES.iter().enumerate() {
            sqlx::query("INSERT INTO recruitment_stages (tenant_id, code, label, kind, position) VALUES ($1,$2,$3,$4,$5)")
                .bind(tenant_id)
                .bind(code)
                .bind(label)
                .bind(kind)
                .bind(i as i32)
                .execute(&mut *tx)
                .await?;
        }
    }
    let rows = sqlx::query_as(
        "SELECT id, code, label, kind, position, active FROM recruitment_stages WHERE tenant_id = $1 ORDER BY position, label",
    )
    .bind(tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(rows)
}

async fn list_stages(State(s): State<AppState>, auth: Auth) -> AppResult<Json<Vec<StageDto>>> {
    let t = auth.require(Permission::RecruitmentRead)?;
    Ok(Json(ensure_stages(&s, t.tenant_id).await?))
}

#[derive(Deserialize)]
struct NewStage {
    code: String,
    label: String,
    kind: String,
    position: Option<i32>,
}

async fn create_stage(
    State(s): State<AppState>,
    auth: Auth,
    Json(b): Json<NewStage>,
) -> AppResult<(StatusCode, Json<StageDto>)> {
    let t = auth.require(Permission::RecruitmentManage)?;
    let code = b.code.trim().to_uppercase();
    ensure(
        !code.is_empty()
            && code.len() <= 20
            && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "code : lettres, chiffres et _ (20 caractères maximum)",
    )?;
    ensure(
        (1..=60).contains(&b.label.trim().chars().count()),
        "libellé : 1 à 60 caractères",
    )?;
    ensure(
        ["active", "hired", "rejected"].contains(&b.kind.as_str()),
        "type d'étape invalide",
    )?;
    ensure_stages(&s, t.tenant_id).await?;
    let row: StageDto = sqlx::query_as(
        "INSERT INTO recruitment_stages (tenant_id, code, label, kind, position)
         VALUES ($1,$2,$3,$4,COALESCE($5, (SELECT COALESCE(max(position),0)+1 FROM recruitment_stages WHERE tenant_id = $1)))
         RETURNING id, code, label, kind, position, active",
    )
    .bind(t.tenant_id)
    .bind(&code)
    .bind(b.label.trim())
    .bind(&b.kind)
    .bind(b.position)
    .fetch_one(&s.db)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(d) if d.is_unique_violation() => AppError::Conflict("ce code d'étape existe déjà".into()),
        e => e.into(),
    })?;
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "recruitment_stage.create",
        "recruitment_stage",
        Some(row.id.to_string()),
        json!({"code": code, "kind": b.kind}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[derive(Deserialize)]
struct UpdateStage {
    label: Option<String>,
    position: Option<i32>,
    active: Option<bool>,
}

async fn update_stage(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<UpdateStage>,
) -> AppResult<Json<StageDto>> {
    let t = auth.require(Permission::RecruitmentManage)?;
    if let Some(l) = &b.label {
        ensure(
            (1..=60).contains(&l.trim().chars().count()),
            "libellé : 1 à 60 caractères",
        )?;
    }
    let row: StageDto = sqlx::query_as(
        "UPDATE recruitment_stages SET label = COALESCE($3, label), position = COALESCE($4, position), active = COALESCE($5, active)
         WHERE id = $1 AND tenant_id = $2 RETURNING id, code, label, kind, position, active",
    )
    .bind(id)
    .bind(t.tenant_id)
    .bind(b.label.as_deref().map(str::trim))
    .bind(b.position)
    .bind(b.active)
    .fetch_optional(&s.db)
    .await?
    .ok_or(AppError::NotFound)?;
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "recruitment_stage.update",
        "recruitment_stage",
        Some(id.to_string()),
        json!({"label": b.label, "position": b.position, "active": b.active}),
    )
    .await?;
    Ok(Json(row))
}

// ---------- Postes ----------

#[derive(Serialize, sqlx::FromRow)]
struct OpeningDto {
    id: Uuid,
    title: String,
    description: Option<String>,
    department_id: Option<Uuid>,
    position_id: Option<Uuid>,
    headcount: i32,
    status: String,
    created_at: DateTime<Utc>,
    opened_at: Option<DateTime<Utc>>,
    closed_at: Option<DateTime<Utc>>,
    applications: i64,
    hired: i64,
}

const OPENING_SELECT: &str = "SELECT o.id, o.title, o.description, o.department_id, o.position_id, o.headcount, o.status,
        o.created_at, o.opened_at, o.closed_at,
        (SELECT count(*) FROM applications a WHERE a.opening_id = o.id AND a.tenant_id = o.tenant_id) AS applications,
        (SELECT count(*) FROM applications a WHERE a.opening_id = o.id AND a.tenant_id = o.tenant_id AND a.hired_employee_id IS NOT NULL) AS hired
    FROM job_openings o";

#[derive(Deserialize)]
struct OpeningQuery {
    status: Option<String>,
}

async fn list_openings(
    State(s): State<AppState>,
    auth: Auth,
    Query(q): Query<OpeningQuery>,
) -> AppResult<Json<Vec<OpeningDto>>> {
    let t = auth.require(Permission::RecruitmentRead)?;
    let rows = sqlx::query_as(&format!(
        "{OPENING_SELECT} WHERE o.tenant_id = $1 AND ($2::text IS NULL OR o.status = $2) ORDER BY o.created_at DESC LIMIT 300"
    ))
    .bind(t.tenant_id)
    .bind(q.status)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct NewOpening {
    title: String,
    description: Option<String>,
    department_id: Option<Uuid>,
    position_id: Option<Uuid>,
    headcount: Option<i32>,
}

async fn create_opening(
    State(s): State<AppState>,
    auth: Auth,
    Json(b): Json<NewOpening>,
) -> AppResult<(StatusCode, Json<OpeningDto>)> {
    let t = auth.require(Permission::RecruitmentManage)?;
    ensure(
        (1..=120).contains(&b.title.trim().chars().count()),
        "intitulé : 1 à 120 caractères",
    )?;
    let hc = b.headcount.unwrap_or(1);
    ensure((1..=500).contains(&hc), "effectif : 1 à 500")?;
    if let Some(d) = &b.description {
        ensure(
            d.chars().count() <= 5000,
            "description : 5000 caractères maximum",
        )?;
    }
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO job_openings (tenant_id, title, description, department_id, position_id, headcount, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id",
    )
    .bind(t.tenant_id)
    .bind(b.title.trim())
    .bind(b.description.as_deref().map(str::trim).filter(|d| !d.is_empty()))
    .bind(b.department_id)
    .bind(b.position_id)
    .bind(hc)
    .bind(auth.user_id)
    .fetch_one(&s.db)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(d) if d.is_foreign_key_violation() => AppError::Validation("service ou poste inconnu".into()),
        e => e.into(),
    })?;
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "opening.create",
        "job_opening",
        Some(id.to_string()),
        json!({"title": b.title.trim(), "headcount": hc}),
    )
    .await?;
    let row = sqlx::query_as(&format!("{OPENING_SELECT} WHERE o.id = $1"))
        .bind(id)
        .fetch_one(&s.db)
        .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[derive(Deserialize)]
struct StatusBody {
    status: String,
}

async fn set_opening_status(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<StatusBody>,
) -> AppResult<Json<OpeningDto>> {
    let t = auth.require(Permission::RecruitmentManage)?;
    ensure(
        ["open", "closed", "cancelled"].contains(&b.status.as_str()),
        "statut : open, closed ou cancelled",
    )?;
    let mut tx = s.db.begin().await?;
    let (cur,): (String,) = sqlx::query_as(
        "SELECT status FROM job_openings WHERE id = $1 AND tenant_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    let allowed = matches!(
        (cur.as_str(), b.status.as_str()),
        ("draft", "open") | ("draft", "cancelled") | ("open", "closed") | ("open", "cancelled")
    );
    if !allowed {
        return Err(AppError::Conflict(format!(
            "transition impossible : {cur} → {}",
            b.status
        )));
    }
    sqlx::query(
        "UPDATE job_openings SET status = $3, opened_at = CASE WHEN $3 = 'open' THEN now() ELSE opened_at END,
                closed_at = CASE WHEN $3 IN ('closed','cancelled') THEN now() ELSE closed_at END WHERE id = $1 AND tenant_id = $2",
    )
    .bind(id)
    .bind(t.tenant_id)
    .bind(&b.status)
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "opening.status",
        "job_opening",
        Some(id.to_string()),
        json!({"from": cur, "to": b.status}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{OPENING_SELECT} WHERE o.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}

// ---------- Candidatures ----------

#[derive(Serialize, sqlx::FromRow)]
struct ApplicationDto {
    id: Uuid,
    opening_id: Uuid,
    candidate_id: Uuid,
    first_name: String,
    last_name: String,
    email: Option<String>,
    phone: Option<String>,
    source: Option<String>,
    anonymized: bool,
    stage_id: Uuid,
    stage_code: String,
    stage_label: String,
    stage_kind: String,
    rejection_reason: Option<String>,
    hired_employee_id: Option<Uuid>,
    average_rating: Option<f64>,
    created_at: DateTime<Utc>,
}

const APP_SELECT: &str = "SELECT a.id, a.opening_id, a.candidate_id, c.first_name, c.last_name, c.email, c.phone, c.source,
        (c.anonymized_at IS NOT NULL) AS anonymized, a.stage_id, s.code AS stage_code, s.label AS stage_label, s.kind AS stage_kind,
        a.rejection_reason, a.hired_employee_id,
        (SELECT avg(e.rating)::float8 FROM application_evaluations e WHERE e.application_id = a.id AND e.tenant_id = a.tenant_id) AS average_rating,
        a.created_at
    FROM applications a
    JOIN candidates c ON c.id = a.candidate_id AND c.tenant_id = a.tenant_id
    JOIN recruitment_stages s ON s.id = a.stage_id AND s.tenant_id = a.tenant_id";

async fn list_applications(
    State(s): State<AppState>,
    auth: Auth,
    Path(opening_id): Path<Uuid>,
) -> AppResult<Json<Vec<ApplicationDto>>> {
    let t = auth.require(Permission::RecruitmentRead)?;
    let rows = sqlx::query_as(&format!(
        "{APP_SELECT} WHERE a.tenant_id = $1 AND a.opening_id = $2 ORDER BY s.position, a.created_at"
    ))
    .bind(t.tenant_id)
    .bind(opening_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct NewCandidate {
    first_name: String,
    last_name: String,
    email: Option<String>,
    phone: Option<String>,
    source: Option<String>,
}

fn clean(v: &Option<String>) -> Option<String> {
    v.as_deref()
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(str::to_string)
}

async fn create_application(
    State(s): State<AppState>,
    auth: Auth,
    Path(opening_id): Path<Uuid>,
    Json(b): Json<NewCandidate>,
) -> AppResult<(StatusCode, Json<ApplicationDto>)> {
    let t = auth.require(Permission::RecruitmentManage)?;
    ensure(
        (1..=80).contains(&b.first_name.trim().chars().count()),
        "prénom : 1 à 80 caractères",
    )?;
    ensure(
        (1..=80).contains(&b.last_name.trim().chars().count()),
        "nom : 1 à 80 caractères",
    )?;
    let email = clean(&b.email).map(|e| e.to_lowercase());
    if let Some(e) = &email {
        ensure(
            e.len() <= 200 && e.contains('@') && !e.contains(' '),
            "courriel invalide",
        )?;
    }
    let phone = clean(&b.phone);
    ensure(
        phone.as_deref().is_none_or(|p| p.chars().count() <= 40),
        "téléphone : 40 caractères maximum",
    )?;
    let source = clean(&b.source);
    ensure(
        source.as_deref().is_none_or(|p| p.chars().count() <= 80),
        "source : 80 caractères maximum",
    )?;
    let stages = ensure_stages(&s, t.tenant_id).await?;
    let first = stages
        .iter()
        .find(|x| x.active && x.kind == "active")
        .ok_or_else(|| {
            AppError::Validation("aucune étape active de départ : en créer une".into())
        })?;
    let mut tx = s.db.begin().await?;
    let (st,): (String,) = sqlx::query_as(
        "SELECT status FROM job_openings WHERE id = $1 AND tenant_id = $2 FOR SHARE",
    )
    .bind(opening_id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if st != "open" {
        return Err(AppError::Conflict(
            "le poste n'est pas ouvert aux candidatures".into(),
        ));
    }
    // Un candidat existant (même courriel) est réutilisé ; un candidat anonymisé n'est jamais ré-identifié.
    let existing: Option<(Uuid, bool)> = match &email {
        Some(e) => sqlx::query_as("SELECT id, anonymized_at IS NOT NULL FROM candidates WHERE tenant_id = $1 AND lower(email) = $2")
            .bind(t.tenant_id)
            .bind(e)
            .fetch_optional(&mut *tx)
            .await?,
        None => None,
    };
    let candidate_id = match existing {
        Some((id, false)) => id,
        _ => {
            let (id,): (Uuid,) = sqlx::query_as(
                "INSERT INTO candidates (tenant_id, first_name, last_name, email, phone, source, created_by)
                 VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id",
            )
            .bind(t.tenant_id)
            .bind(b.first_name.trim())
            .bind(b.last_name.trim())
            // Courriel d'un candidat anonymisé : la contrainte d'unicité ne s'applique plus (courriel effacé).
            .bind(&email)
            .bind(&phone)
            .bind(&source)
            .bind(auth.user_id)
            .fetch_one(&mut *tx)
            .await?;
            id
        }
    };
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO applications (tenant_id, opening_id, candidate_id, stage_id) VALUES ($1,$2,$3,$4) RETURNING id",
    )
    .bind(t.tenant_id)
    .bind(opening_id)
    .bind(candidate_id)
    .bind(first.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(d) if d.is_unique_violation() => AppError::Conflict("ce candidat a déjà postulé à ce poste".into()),
        e => e.into(),
    })?;
    sqlx::query("INSERT INTO application_events (tenant_id, application_id, to_stage_id, note, by_user) VALUES ($1,$2,$3,'Candidature enregistrée',$4)")
        .bind(t.tenant_id)
        .bind(id)
        .bind(first.id)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "application.create",
        "application",
        Some(id.to_string()),
        json!({"opening_id": opening_id, "candidate_id": candidate_id}),
    )
    .await?;
    tx.commit().await?;
    let row = sqlx::query_as(&format!("{APP_SELECT} WHERE a.id = $1"))
        .bind(id)
        .fetch_one(&s.db)
        .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[derive(Serialize, sqlx::FromRow)]
struct EventDto {
    from_stage: Option<String>,
    to_stage: String,
    note: Option<String>,
    at: DateTime<Utc>,
}

#[derive(Serialize, sqlx::FromRow)]
struct EvaluationDto {
    id: Uuid,
    rating: i32,
    comment: Option<String>,
    at: DateTime<Utc>,
}

#[derive(Serialize)]
struct ApplicationDetail {
    application: ApplicationDto,
    events: Vec<EventDto>,
    evaluations: Vec<EvaluationDto>,
}

async fn application_detail(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<ApplicationDetail>> {
    let t = auth.require(Permission::RecruitmentRead)?;
    let application: ApplicationDto = sqlx::query_as(&format!(
        "{APP_SELECT} WHERE a.id = $1 AND a.tenant_id = $2"
    ))
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&s.db)
    .await?
    .ok_or(AppError::NotFound)?;
    let events = sqlx::query_as(
        "SELECT f.label AS from_stage, s.label AS to_stage, e.note, e.at FROM application_events e
         JOIN recruitment_stages s ON s.id = e.to_stage_id AND s.tenant_id = e.tenant_id
         LEFT JOIN recruitment_stages f ON f.id = e.from_stage_id AND f.tenant_id = e.tenant_id
         WHERE e.application_id = $1 AND e.tenant_id = $2 ORDER BY e.at",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_all(&s.db)
    .await?;
    let evaluations = sqlx::query_as(
        "SELECT id, rating, comment, at FROM application_evaluations WHERE application_id = $1 AND tenant_id = $2 ORDER BY at",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(ApplicationDetail {
        application,
        events,
        evaluations,
    }))
}

#[derive(Deserialize)]
struct MoveBody {
    stage_id: Uuid,
    note: Option<String>,
}

async fn move_application(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<MoveBody>,
) -> AppResult<Json<ApplicationDto>> {
    let t = auth.require(Permission::RecruitmentManage)?;
    let note = clean(&b.note);
    ensure(
        note.as_deref().is_none_or(|n| n.chars().count() <= 500),
        "note : 500 caractères maximum",
    )?;
    let mut tx = s.db.begin().await?;
    let cur: (Uuid, Option<Uuid>, String) = sqlx::query_as(
        "SELECT a.stage_id, a.hired_employee_id, o.status FROM applications a
         JOIN job_openings o ON o.id = a.opening_id AND o.tenant_id = a.tenant_id
         WHERE a.id = $1 AND a.tenant_id = $2 FOR UPDATE OF a",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if cur.1.is_some() {
        return Err(AppError::Conflict(
            "candidature embauchée : étape figée".into(),
        ));
    }
    if cur.2 != "open" {
        return Err(AppError::Conflict("le poste n'est plus ouvert".into()));
    }
    let (kind, active): (String, bool) = sqlx::query_as(
        "SELECT kind, active FROM recruitment_stages WHERE id = $1 AND tenant_id = $2",
    )
    .bind(b.stage_id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::Validation("étape inconnue".into()))?;
    ensure(active, "étape désactivée")?;
    // L'embauche passe uniquement par l'action « embaucher » (qui crée la fiche employé).
    ensure(
        kind != "hired",
        "pour embaucher, utiliser l'action d'embauche",
    )?;
    if kind == "rejected" {
        ensure(note.is_some(), "un refus doit être motivé")?;
    }
    sqlx::query("UPDATE applications SET stage_id = $3, rejection_reason = $4, updated_at = now() WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(t.tenant_id)
        .bind(b.stage_id)
        .bind(if kind == "rejected" { note.clone() } else { None })
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO application_events (tenant_id, application_id, from_stage_id, to_stage_id, note, by_user) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(t.tenant_id)
        .bind(id)
        .bind(cur.0)
        .bind(b.stage_id)
        .bind(&note)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "application.move",
        "application",
        Some(id.to_string()),
        json!({"from": cur.0, "to": b.stage_id, "kind": kind}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{APP_SELECT} WHERE a.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}

#[derive(Deserialize)]
struct EvaluationBody {
    rating: i32,
    comment: Option<String>,
}

async fn add_evaluation(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<EvaluationBody>,
) -> AppResult<(StatusCode, Json<EvaluationDto>)> {
    let t = auth.require(Permission::RecruitmentManage)?;
    ensure((1..=5).contains(&b.rating), "note : 1 à 5")?;
    let comment = clean(&b.comment);
    ensure(
        comment.as_deref().is_none_or(|c| c.chars().count() <= 2000),
        "commentaire : 2000 caractères maximum",
    )?;
    let found: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM applications WHERE id = $1 AND tenant_id = $2")
            .bind(id)
            .bind(t.tenant_id)
            .fetch_optional(&s.db)
            .await?;
    found.ok_or(AppError::NotFound)?;
    let row: EvaluationDto = sqlx::query_as(
        "INSERT INTO application_evaluations (tenant_id, application_id, rating, comment, by_user) VALUES ($1,$2,$3,$4,$5)
         RETURNING id, rating, comment, at",
    )
    .bind(t.tenant_id)
    .bind(id)
    .bind(b.rating)
    .bind(&comment)
    .bind(auth.user_id)
    .fetch_one(&s.db)
    .await?;
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "application.evaluate",
        "application",
        Some(id.to_string()),
        json!({"rating": b.rating}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[derive(Deserialize)]
struct HireBody {
    matricule: String,
    hire_date: NaiveDate,
    /// Type de contrat choisi par l'utilisateur (cdi, cdd, stage, journalier, consultant) : rien n'est supposé.
    contract_type: String,
    site_id: Option<Uuid>,
    manager_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
struct HireRow {
    stage_id: Uuid,
    hired_employee_id: Option<Uuid>,
    opening_status: String,
    first_name: String,
    last_name: String,
    email: Option<String>,
    phone: Option<String>,
    department_id: Option<Uuid>,
    position_id: Option<Uuid>,
    anonymized: bool,
}

/// Embauche : crée la fiche employé (service et poste repris de l'offre), fige la candidature à l'étape « embauché ».
async fn hire(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Json(b): Json<HireBody>,
) -> AppResult<Json<ApplicationDto>> {
    let t = auth.require(Permission::RecruitmentManage)?;
    // Création d'employé : même exigence que la gestion des employés.
    ensure(
        mysuite_shared::permissions::has_permission(t.role, Permission::EmployeesManage),
        "l'embauche crée une fiche employé : droit de gestion des employés requis",
    )
    .map_err(|_| AppError::Forbidden)?;
    ensure(
        !b.matricule.trim().is_empty() && b.matricule.trim().len() <= 40,
        "matricule : 1 à 40 caractères",
    )?;
    ensure(
        ["cdi", "cdd", "stage", "journalier", "consultant"].contains(&b.contract_type.as_str()),
        "type de contrat invalide",
    )?;
    stages_for_hire(&s, t.tenant_id).await?;
    let mut tx = s.db.begin().await?;
    let a: HireRow = sqlx::query_as(
        "SELECT a.stage_id, a.hired_employee_id, o.status AS opening_status, c.first_name, c.last_name, c.email, c.phone,
                o.department_id, o.position_id, (c.anonymized_at IS NOT NULL) AS anonymized
         FROM applications a
         JOIN job_openings o ON o.id = a.opening_id AND o.tenant_id = a.tenant_id
         JOIN candidates c ON c.id = a.candidate_id AND c.tenant_id = a.tenant_id
         WHERE a.id = $1 AND a.tenant_id = $2 FOR UPDATE OF a",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if a.hired_employee_id.is_some() {
        return Err(AppError::Conflict("candidature déjà embauchée".into()));
    }
    if a.opening_status != "open" {
        return Err(AppError::Conflict("le poste n'est plus ouvert".into()));
    }
    if a.anonymized {
        return Err(AppError::Conflict(
            "candidat anonymisé : embauche impossible".into(),
        ));
    }
    let hired_stage: (Uuid,) = sqlx::query_as(
        "SELECT id FROM recruitment_stages WHERE tenant_id = $1 AND kind = 'hired' AND active ORDER BY position LIMIT 1",
    )
    .bind(t.tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::Validation("aucune étape « embauché » active".into()))?;
    let (emp,): (Uuid,) = sqlx::query_as(
        "INSERT INTO employees (tenant_id, matricule, first_name, last_name, email, phone, hire_date, status, contract_type,
                                site_id, department_id, position_id, manager_id, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,'active',$8,$9,$10,$11,$12,$13) RETURNING id",
    )
    .bind(t.tenant_id)
    .bind(b.matricule.trim())
    .bind(&a.first_name)
    .bind(&a.last_name)
    .bind(&a.email)
    .bind(&a.phone)
    .bind(b.hire_date)
    .bind(&b.contract_type)
    .bind(b.site_id)
    .bind(a.department_id)
    .bind(a.position_id)
    .bind(b.manager_id)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(d) if d.is_unique_violation() => AppError::Conflict("ce matricule existe déjà".into()),
        sqlx::Error::Database(d) if d.is_foreign_key_violation() => AppError::Validation("site ou responsable inconnu".into()),
        e => e.into(),
    })?;
    sqlx::query("UPDATE applications SET stage_id = $3, hired_employee_id = $4, rejection_reason = NULL, updated_at = now() WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(t.tenant_id)
        .bind(hired_stage.0)
        .bind(emp)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO application_events (tenant_id, application_id, from_stage_id, to_stage_id, note, by_user) VALUES ($1,$2,$3,$4,'Embauche',$5)")
        .bind(t.tenant_id)
        .bind(id)
        .bind(a.stage_id)
        .bind(hired_stage.0)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "application.hire",
        "application",
        Some(id.to_string()),
        json!({"employee_id": emp, "matricule": b.matricule.trim()}),
    )
    .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "employee.create",
        "employee",
        Some(emp.to_string()),
        json!({"matricule": b.matricule.trim(), "origin": "recruitment"}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        sqlx::query_as(&format!("{APP_SELECT} WHERE a.id = $1"))
            .bind(id)
            .fetch_one(&s.db)
            .await?,
    ))
}

async fn stages_for_hire(s: &AppState, tenant_id: Uuid) -> AppResult<()> {
    ensure_stages(s, tenant_id).await.map(|_| ())
}

/// Efface les données personnelles du candidat (nom, courriel, téléphone, source, textes libres) ; les candidatures,
/// étapes et notes chiffrées restent pour les statistiques. Irréversible. Impossible tant qu'une candidature est en cours.
async fn anonymize(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    let t = auth.require(Permission::RecruitmentManage)?;
    let mut tx = s.db.begin().await?;
    let cur: (bool,) = sqlx::query_as("SELECT anonymized_at IS NOT NULL FROM candidates WHERE id = $1 AND tenant_id = $2 FOR UPDATE")
        .bind(id)
        .bind(t.tenant_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound)?;
    if cur.0 {
        return Err(AppError::Conflict("déjà anonymisé".into()));
    }
    let (open,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM applications a JOIN recruitment_stages s ON s.id = a.stage_id AND s.tenant_id = a.tenant_id
         WHERE a.candidate_id = $1 AND a.tenant_id = $2 AND s.kind = 'active'",
    )
    .bind(id)
    .bind(t.tenant_id)
    .fetch_one(&mut *tx)
    .await?;
    if open > 0 {
        return Err(AppError::Conflict(
            "une candidature est encore en cours : la clore (refus ou embauche) d'abord".into(),
        ));
    }
    sqlx::query("UPDATE candidates SET first_name = 'Anonymisé', last_name = 'Anonymisé', email = NULL, phone = NULL, source = NULL, anonymized_at = now() WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(t.tenant_id)
        .execute(&mut *tx)
        .await?;
    // Textes libres (motifs, notes d'étape, commentaires d'évaluation) : effacés, car ils peuvent citer la personne.
    sqlx::query("UPDATE application_events SET note = NULL WHERE tenant_id = $2 AND application_id IN (SELECT id FROM applications WHERE candidate_id = $1 AND tenant_id = $2)")
        .bind(id)
        .bind(t.tenant_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE application_evaluations SET comment = NULL WHERE tenant_id = $2 AND application_id IN (SELECT id FROM applications WHERE candidate_id = $1 AND tenant_id = $2)")
        .bind(id)
        .bind(t.tenant_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE applications SET rejection_reason = NULL WHERE candidate_id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(t.tenant_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "candidate.anonymize",
        "candidate",
        Some(id.to_string()),
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"anonymized": true})))
}
