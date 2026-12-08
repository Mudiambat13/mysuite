//! Métriques au format texte Prometheus, sans dépendance supplémentaire. Aucune donnée personnelle ni identifiant
//! de société : seulement des compteurs techniques, avec pour étiquette la **route** (modèle `/employees/{id}`,
//! jamais l'URL réelle), le verbe et le code de statut. L'endpoint `/metrics` n'est pas relayé par le proxy web : il
//! est destiné au réseau interne ; `METRICS_TOKEN` (facultatif) exige en plus un jeton `Authorization: Bearer`.

use crate::state::AppState;
use axum::{
    extract::{MatchedPath, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fmt::Write,
    sync::{
        Mutex,
        atomic::{AtomicI64, AtomicU64, Ordering},
    },
    time::Instant,
};

const BUCKETS: [f64; 10] = [0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0];

#[derive(Default)]
struct Hist {
    counts: [u64; BUCKETS.len()],
    count: u64,
    sum: f64,
}

pub struct Metrics {
    started: Instant,
    requests: Mutex<BTreeMap<(String, String, u16), u64>>,
    durations: Mutex<BTreeMap<String, Hist>>,
    in_flight: AtomicI64,
    pub rate_limited: AtomicU64,
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            requests: Mutex::default(),
            durations: Mutex::default(),
            in_flight: AtomicI64::new(0),
            rate_limited: AtomicU64::new(0),
        }
    }
}

impl Metrics {
    fn observe(&self, method: &str, route: &str, status: u16, secs: f64) {
        if let Ok(mut r) = self.requests.lock() {
            *r.entry((method.to_string(), route.to_string(), status))
                .or_default() += 1;
        }
        if let Ok(mut d) = self.durations.lock() {
            let h = d.entry(route.to_string()).or_default();
            h.count += 1;
            h.sum += secs;
            for (i, b) in BUCKETS.iter().enumerate() {
                if secs <= *b {
                    h.counts[i] += 1;
                }
            }
        }
    }

    /// Texte d'exposition Prometheus (version 0.0.4).
    pub fn render(&self, pool_size: u32, pool_idle: usize) -> String {
        let mut o = String::new();
        let _ = writeln!(
            o,
            "# HELP mysuite_build_info Version de l'application.\n# TYPE mysuite_build_info gauge"
        );
        let _ = writeln!(
            o,
            "mysuite_build_info{{version=\"{}\"}} 1",
            env!("CARGO_PKG_VERSION")
        );
        let _ = writeln!(
            o,
            "# HELP mysuite_uptime_seconds Durée depuis le démarrage.\n# TYPE mysuite_uptime_seconds gauge"
        );
        let _ = writeln!(
            o,
            "mysuite_uptime_seconds {}",
            self.started.elapsed().as_secs()
        );
        let _ = writeln!(
            o,
            "# HELP mysuite_http_in_flight Requêtes en cours.\n# TYPE mysuite_http_in_flight gauge"
        );
        let _ = writeln!(
            o,
            "mysuite_http_in_flight {}",
            self.in_flight.load(Ordering::Relaxed)
        );
        let _ = writeln!(
            o,
            "# HELP mysuite_db_pool_connections Connexions du pool PostgreSQL.\n# TYPE mysuite_db_pool_connections gauge"
        );
        let _ = writeln!(
            o,
            "mysuite_db_pool_connections{{state=\"open\"}} {pool_size}"
        );
        let _ = writeln!(
            o,
            "mysuite_db_pool_connections{{state=\"idle\"}} {pool_idle}"
        );
        let _ = writeln!(
            o,
            "# HELP mysuite_auth_rate_limited_total Requêtes d'authentification refusées par la limitation de débit.\n# TYPE mysuite_auth_rate_limited_total counter"
        );
        let _ = writeln!(
            o,
            "mysuite_auth_rate_limited_total {}",
            self.rate_limited.load(Ordering::Relaxed)
        );
        let _ = writeln!(
            o,
            "# HELP mysuite_http_requests_total Requêtes HTTP.\n# TYPE mysuite_http_requests_total counter"
        );
        if let Ok(r) = self.requests.lock() {
            for ((m, route, s), n) in r.iter() {
                let _ = writeln!(
                    o,
                    "mysuite_http_requests_total{{method=\"{m}\",route=\"{}\",status=\"{s}\"}} {n}",
                    esc(route)
                );
            }
        }
        let _ = writeln!(
            o,
            "# HELP mysuite_http_request_duration_seconds Durée des requêtes par route.\n# TYPE mysuite_http_request_duration_seconds histogram"
        );
        if let Ok(d) = self.durations.lock() {
            for (route, h) in d.iter() {
                let route = esc(route);
                for (i, b) in BUCKETS.iter().enumerate() {
                    let _ = writeln!(
                        o,
                        "mysuite_http_request_duration_seconds_bucket{{route=\"{route}\",le=\"{b}\"}} {}",
                        h.counts[i]
                    );
                }
                let _ = writeln!(
                    o,
                    "mysuite_http_request_duration_seconds_bucket{{route=\"{route}\",le=\"+Inf\"}} {}",
                    h.count
                );
                let _ = writeln!(
                    o,
                    "mysuite_http_request_duration_seconds_sum{{route=\"{route}\"}} {}",
                    h.sum
                );
                let _ = writeln!(
                    o,
                    "mysuite_http_request_duration_seconds_count{{route=\"{route}\"}} {}",
                    h.count
                );
            }
        }
        o
    }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', " ")
}

/// Mesure chaque requête ; la route est le modèle apparié (`unmatched` si aucune : cardinalité bornée).
pub async fn track(State(s): State<AppState>, req: Request, next: Next) -> Response {
    let method = req.method().as_str().to_string();
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map(|m| m.as_str().to_string())
        .unwrap_or_else(|| "unmatched".into());
    let t0 = Instant::now();
    s.metrics.in_flight.fetch_add(1, Ordering::Relaxed);
    let resp = next.run(req).await;
    s.metrics.in_flight.fetch_sub(1, Ordering::Relaxed);
    s.metrics.observe(
        &method,
        &route,
        resp.status().as_u16(),
        t0.elapsed().as_secs_f64(),
    );
    resp
}

fn token_ok(expected: &str, headers: &HeaderMap) -> bool {
    let got = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");
    // Comparaison des empreintes : pas de fuite par la longueur ni par le début commun.
    Sha256::digest(got.as_bytes()) == Sha256::digest(expected.as_bytes())
}

pub async fn endpoint(State(s): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(t) = s.config.metrics_token.as_deref()
        && !token_ok(t, &headers)
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let body = s.metrics.render(s.db.size(), s.db.num_idle());
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        body,
    )
        .into_response()
}
