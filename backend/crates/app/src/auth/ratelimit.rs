//! Limitation de débit par adresse IP sur les routes d'authentification (en mémoire, fenêtre fixe).
//!
//! Complète le verrouillage par compte : il freine le bourrage d'identifiants et l'énumération depuis une
//! même source. Derrière le proxy fourni (Caddy), `X-Forwarded-For` contient l'adresse réelle du client ;
//! une API exposée directement ne doit pas se fier à cet en-tête (voir la doc d'exploitation).
//! Limite : état local à une instance (à partager via Redis si plusieurs instances).

use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};

use crate::{error::AppError, state::AppState};

const WINDOW: Duration = Duration::from_secs(60);
const MAX_TRACKED: usize = 10_000;

type Table = HashMap<String, (Instant, u32)>;

fn table() -> &'static Mutex<Table> {
    static T: OnceLock<Mutex<Table>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Retourne `true` si la requête est autorisée.
fn allow(key: &str, now: Instant, max: u32, t: &mut Table) -> bool {
    if t.len() >= MAX_TRACKED {
        t.retain(|_, (start, _)| now.duration_since(*start) < WINDOW);
    }
    let e = t.entry(key.to_string()).or_insert((now, 0));
    if now.duration_since(e.0) >= WINDOW {
        *e = (now, 0);
    }
    e.1 += 1;
    e.1 <= max
}

/// Routes publiques sensibles : connexion, second facteur, activation d'un lien de réinitialisation.
const LIMITED: [&str; 3] = ["/auth/login", "/auth/login/mfa", "/auth/reset-password"];

pub async fn auth_rate_limit(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let max = state.config.auth_rate_limit;
    let path = req.uri().path();
    if max == 0 || !LIMITED.iter().any(|p| path.ends_with(p)) {
        return Ok(next.run(req).await);
    }
    let ip = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "inconnu".into());
    let ok = {
        let mut t = table().lock().unwrap_or_else(|e| e.into_inner());
        allow(&ip, Instant::now(), max, &mut t)
    };
    if !ok {
        state
            .metrics
            .rate_limited
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return Err(AppError::TooManyAttempts);
    }
    Ok(next.run(req).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_the_limit_and_resets_with_the_window() {
        let mut t = Table::new();
        let t0 = Instant::now();
        for _ in 0..3 {
            assert!(allow("1.2.3.4", t0, 3, &mut t));
        }
        assert!(!allow("1.2.3.4", t0, 3, &mut t));
        assert!(allow("5.6.7.8", t0, 3, &mut t), "autre source non affectée");
        assert!(allow("1.2.3.4", t0 + WINDOW, 3, &mut t));
    }
}
