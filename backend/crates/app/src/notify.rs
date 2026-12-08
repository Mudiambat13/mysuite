//! Notifications dans l'application. Envoi « au mieux » : une erreur est journalisée et n'empêche jamais l'action
//! métier. Contenu volontairement générique (aucun montant, motif ni donnée sensible) ; le lien renvoie vers l'écran
//! concerné, où les droits habituels s'appliquent.

use crate::state::AppState;
use uuid::Uuid;

async fn insert(
    s: &AppState,
    tenant: Uuid,
    user: Uuid,
    kind: &str,
    title: &str,
    body: Option<&str>,
    link: &str,
) {
    if let Err(e) = sqlx::query(
        "INSERT INTO notifications (tenant_id, user_id, kind, title, body, link) VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(tenant)
    .bind(user)
    .bind(kind)
    .bind(title)
    .bind(body)
    .bind(link)
    .execute(&s.db)
    .await
    {
        tracing::warn!("notification non enregistrée : {e}");
        return;
    }
    email_if_enabled(s, tenant, user, title, link);
}

/// Courriel facultatif : SMTP configuré et préférence activée par l'utilisateur. Tâche détachée : l'action métier
/// n'attend jamais le serveur de messagerie, et un échec est seulement journalisé.
fn email_if_enabled(s: &AppState, tenant: Uuid, user: Uuid, title: &str, link: &str) {
    let Some(cfg) = s.config.smtp.clone() else {
        return;
    };
    let (db, title, link) = (s.db.clone(), title.to_string(), link.to_string());
    tokio::spawn(async move {
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT u.email, t.name FROM notification_preferences p
             JOIN users u ON u.id = p.user_id JOIN tenants t ON t.id = p.tenant_id
             WHERE p.tenant_id = $1 AND p.user_id = $2 AND p.email_enabled AND u.status = 'active'",
        )
        .bind(tenant)
        .bind(user)
        .fetch_optional(&db)
        .await
        .ok()
        .flatten();
        if let Some((email, company)) = row
            && let Err(e) =
                crate::mail::send_notification(&cfg, &email, &company, &title, &link).await
        {
            tracing::warn!(error = %e, "courriel de notification non envoyé");
        }
    });
}

/// Utilisateur lié à un dossier employé de la société.
async fn user_of_employee(s: &AppState, tenant: Uuid, employee: Uuid) -> Option<Uuid> {
    sqlx::query_as::<_, (Option<Uuid>,)>(
        "SELECT user_id FROM employees WHERE id = $1 AND tenant_id = $2",
    )
    .bind(employee)
    .bind(tenant)
    .fetch_optional(&s.db)
    .await
    .ok()
    .flatten()
    .and_then(|r| r.0)
}

async fn manager_user_of(s: &AppState, tenant: Uuid, employee: Uuid) -> Option<Uuid> {
    let m: Option<(Option<Uuid>,)> =
        sqlx::query_as("SELECT m.user_id FROM employees e JOIN employees m ON m.id = e.manager_id AND m.tenant_id = e.tenant_id WHERE e.id = $1 AND e.tenant_id = $2")
            .bind(employee)
            .bind(tenant)
            .fetch_optional(&s.db)
            .await
            .ok()
            .flatten();
    m.and_then(|r| r.0)
}

async fn users_with_roles(s: &AppState, tenant: Uuid, roles: &[&str]) -> Vec<Uuid> {
    let roles: Vec<String> = roles.iter().map(|r| r.to_string()).collect();
    sqlx::query_as::<_, (Uuid,)>(
        "SELECT user_id FROM memberships WHERE tenant_id = $1 AND role = ANY($2)",
    )
    .bind(tenant)
    .bind(&roles)
    .fetch_all(&s.db)
    .await
    .map(|v| v.into_iter().map(|r| r.0).collect())
    .unwrap_or_default()
}

async fn employee_name(s: &AppState, tenant: Uuid, employee: Uuid) -> String {
    sqlx::query_as::<_, (String,)>(
        "SELECT first_name || ' ' || last_name FROM employees WHERE id = $1 AND tenant_id = $2",
    )
    .bind(employee)
    .bind(tenant)
    .fetch_optional(&s.db)
    .await
    .ok()
    .flatten()
    .map(|r| r.0)
    .unwrap_or_default()
}

/// Contenu d'une notification adressée aux décideurs.
struct Msg<'a> {
    kind: &'a str,
    title: &'a str,
    body: &'a str,
    link: &'a str,
}

/// Notifie le responsable direct (si lié à un compte) et les rôles donnés, sauf l'auteur de l'action.
async fn to_deciders(
    s: &AppState,
    tenant: Uuid,
    actor: Uuid,
    employee: Uuid,
    roles: &[&str],
    m: Msg<'_>,
) {
    let mut users = users_with_roles(s, tenant, roles).await;
    if let Some(mgr) = manager_user_of(s, tenant, employee).await {
        users.push(mgr);
    }
    users.sort();
    users.dedup();
    for u in users.into_iter().filter(|u| *u != actor) {
        insert(s, tenant, u, m.kind, m.title, Some(m.body), m.link).await;
    }
}

pub async fn leave_submitted(s: &AppState, tenant: Uuid, actor: Uuid, request: Uuid) {
    let Ok(Some((emp,))) = sqlx::query_as::<_, (Uuid,)>(
        "SELECT employee_id FROM leave_requests WHERE id = $1 AND tenant_id = $2",
    )
    .bind(request)
    .bind(tenant)
    .fetch_optional(&s.db)
    .await
    else {
        return;
    };
    let name = employee_name(s, tenant, emp).await;
    to_deciders(
        s,
        tenant,
        actor,
        emp,
        &["hr_admin", "hr_manager"],
        Msg {
            kind: "leave.submitted",
            title: "Demande de congé à décider",
            body: &name,
            link: "/leave",
        },
    )
    .await;
}

pub async fn leave_decided(s: &AppState, tenant: Uuid, actor: Uuid, request: Uuid, approved: bool) {
    let Ok(Some((emp,))) = sqlx::query_as::<_, (Uuid,)>(
        "SELECT employee_id FROM leave_requests WHERE id = $1 AND tenant_id = $2",
    )
    .bind(request)
    .bind(tenant)
    .fetch_optional(&s.db)
    .await
    else {
        return;
    };
    if let Some(u) = user_of_employee(s, tenant, emp)
        .await
        .filter(|u| *u != actor)
    {
        let title = if approved {
            "Demande de congé approuvée"
        } else {
            "Demande de congé refusée"
        };
        insert(s, tenant, u, "leave.decided", title, None, "/leave").await;
    }
}

pub async fn expense_submitted(s: &AppState, tenant: Uuid, actor: Uuid, claim: Uuid) {
    let Ok(Some((emp,))) = sqlx::query_as::<_, (Uuid,)>(
        "SELECT employee_id FROM expense_claims WHERE id = $1 AND tenant_id = $2",
    )
    .bind(claim)
    .bind(tenant)
    .fetch_optional(&s.db)
    .await
    else {
        return;
    };
    let name = employee_name(s, tenant, emp).await;
    to_deciders(
        s,
        tenant,
        actor,
        emp,
        &["hr_admin", "hr_manager"],
        Msg {
            kind: "expense.submitted",
            title: "Note de frais à décider",
            body: &name,
            link: "/expenses",
        },
    )
    .await;
}

pub async fn expense_decided(s: &AppState, tenant: Uuid, actor: Uuid, claim: Uuid, approved: bool) {
    let Ok(Some((emp,))) = sqlx::query_as::<_, (Uuid,)>(
        "SELECT employee_id FROM expense_claims WHERE id = $1 AND tenant_id = $2",
    )
    .bind(claim)
    .bind(tenant)
    .fetch_optional(&s.db)
    .await
    else {
        return;
    };
    let name = employee_name(s, tenant, emp).await;
    if approved {
        // La paie peut maintenant rembourser.
        for u in users_with_roles(s, tenant, &["hr_admin", "payroll_manager"])
            .await
            .into_iter()
            .filter(|u| *u != actor)
        {
            insert(
                s,
                tenant,
                u,
                "expense.to_pay",
                "Note de frais à rembourser",
                Some(&name),
                "/expenses",
            )
            .await;
        }
    }
    if let Some(u) = user_of_employee(s, tenant, emp)
        .await
        .filter(|u| *u != actor)
    {
        let title = if approved {
            "Note de frais approuvée"
        } else {
            "Note de frais refusée"
        };
        insert(s, tenant, u, "expense.decided", title, None, "/expenses").await;
    }
}

pub async fn expense_paid(s: &AppState, tenant: Uuid, actor: Uuid, claim: Uuid) {
    let Ok(Some((emp,))) = sqlx::query_as::<_, (Uuid,)>(
        "SELECT employee_id FROM expense_claims WHERE id = $1 AND tenant_id = $2",
    )
    .bind(claim)
    .bind(tenant)
    .fetch_optional(&s.db)
    .await
    else {
        return;
    };
    if let Some(u) = user_of_employee(s, tenant, emp)
        .await
        .filter(|u| *u != actor)
    {
        insert(
            s,
            tenant,
            u,
            "expense.paid",
            "Note de frais remboursée",
            None,
            "/expenses",
        )
        .await;
    }
}

/// Une saisie de paie (heures supplémentaires, rappel, avance ou prêt) attend l'approbation d'une autre personne.
pub async fn payroll_approval_needed(
    s: &AppState,
    tenant: Uuid,
    actor: Uuid,
    what: &str,
    link: &str,
) {
    for u in users_with_roles(s, tenant, &["hr_admin", "payroll_manager"])
        .await
        .into_iter()
        .filter(|u| *u != actor)
    {
        insert(
            s,
            tenant,
            u,
            "payroll.approval",
            &format!("{what} à approuver"),
            None,
            link,
        )
        .await;
    }
}

pub async fn training_requested(s: &AppState, tenant: Uuid, actor: Uuid, enrollment: Uuid) {
    let Ok(Some((emp,))) = sqlx::query_as::<_, (Uuid,)>(
        "SELECT employee_id FROM training_enrollments WHERE id = $1 AND tenant_id = $2",
    )
    .bind(enrollment)
    .bind(tenant)
    .fetch_optional(&s.db)
    .await
    else {
        return;
    };
    let name = employee_name(s, tenant, emp).await;
    to_deciders(
        s,
        tenant,
        actor,
        emp,
        &["hr_admin", "hr_manager"],
        Msg {
            kind: "training.requested",
            title: "Demande de formation à décider",
            body: &name,
            link: "/training",
        },
    )
    .await;
}

pub async fn training_decided(
    s: &AppState,
    tenant: Uuid,
    actor: Uuid,
    enrollment: Uuid,
    approved: bool,
) {
    let Ok(Some((emp,))) = sqlx::query_as::<_, (Uuid,)>(
        "SELECT employee_id FROM training_enrollments WHERE id = $1 AND tenant_id = $2",
    )
    .bind(enrollment)
    .bind(tenant)
    .fetch_optional(&s.db)
    .await
    else {
        return;
    };
    if let Some(u) = user_of_employee(s, tenant, emp)
        .await
        .filter(|u| *u != actor)
    {
        let title = if approved {
            "Inscription à une formation approuvée"
        } else {
            "Inscription à une formation refusée"
        };
        insert(s, tenant, u, "training.decided", title, None, "/training").await;
    }
}
