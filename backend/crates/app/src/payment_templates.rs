//! Modèles d'export et d'import de paiement personnalisables par banque ou opérateur Mobile Money.
//! Aucun format d'établissement n'est supposé : tout est paramétrable (séparateur, colonnes, libellés de mode,
//! format des montants et des dates, nom de fichier) et versionné.

use crate::{
    audit,
    auth::Auth,
    error::{AppError, AppResult, ensure},
    payments::{self, Orders},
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
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/payment-templates", get(list).post(create))
        .route("/payment-templates/{id}/archive", post(archive))
        .route("/payment-details/import", post(import))
}

pub const SOURCES: [&str; 12] = [
    "matricule",
    "employee_name",
    "method",
    "provider",
    "account",
    "holder_name",
    "net",
    "currency",
    "reference",
    "period",
    "period_end",
    "row_number",
];
const DELIMITERS: [&str; 4] = [",", ";", "\t", "|"];
const DATE_FORMATS: [&str; 4] = ["%d/%m/%Y", "%Y-%m-%d", "%d%m%Y", "%Y%m%d"];
const METHODS: [&str; 3] = ["bank", "mobile_money", "cash"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Column {
    pub header: String,
    /// Une des sources de `SOURCES`, ou `literal:texte` pour une valeur fixe.
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportConfig {
    #[serde(default = "comma")]
    pub delimiter: String,
    #[serde(default = "yes")]
    pub header: bool,
    #[serde(default = "dot")]
    pub decimal_separator: String,
    #[serde(default = "two")]
    pub amount_decimals: u32,
    #[serde(default)]
    pub crlf: bool,
    #[serde(default = "yes")]
    pub bom: bool,
    /// Modes inclus (vide = tous). Ex. `["mobile_money"]` pour un fichier opérateur.
    #[serde(default)]
    pub only_methods: Vec<String>,
    /// Libellés du mode de paiement attendus par l'établissement (ex. `{"bank": "VIR"}`).
    #[serde(default)]
    pub method_labels: BTreeMap<String, String>,
    #[serde(default = "date_fmt")]
    pub date_format: String,
    #[serde(default = "filename")]
    pub filename: String,
    pub columns: Vec<Column>,
}

fn comma() -> String {
    ",".into()
}
fn yes() -> bool {
    true
}
fn dot() -> String {
    ".".into()
}
fn two() -> u32 {
    2
}
fn date_fmt() -> String {
    "%d/%m/%Y".into()
}
fn filename() -> String {
    "paiements-{period}.csv".into()
}

impl ExportConfig {
    /// Format générique utilisé sans modèle : mêmes colonnes que la version 0.6 de l'export.
    pub fn generic() -> Self {
        let c = |h: &str, s: &str| Column {
            header: h.into(),
            source: s.into(),
        };
        Self {
            delimiter: comma(),
            header: true,
            decimal_separator: dot(),
            amount_decimals: 4,
            crlf: false,
            bom: true,
            only_methods: vec![],
            method_labels: BTreeMap::new(),
            date_format: date_fmt(),
            filename: filename(),
            columns: vec![
                c("Matricule", "matricule"),
                c("Nom", "employee_name"),
                c("Mode", "method"),
                c("Banque ou opérateur", "provider"),
                c("Compte", "account"),
                c("Titulaire", "holder_name"),
                c("Montant net", "net"),
                c("Devise", "currency"),
                c("Référence", "reference"),
            ],
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if !DELIMITERS.contains(&self.delimiter.as_str()) {
            return Err("séparateur : « , », « ; », tabulation ou « | »".into());
        }
        if ![".", ","].contains(&self.decimal_separator.as_str()) {
            return Err("séparateur décimal : « . » ou « , »".into());
        }
        if self.decimal_separator == self.delimiter {
            return Err("le séparateur décimal ne peut pas être le séparateur de colonnes".into());
        }
        if self.amount_decimals > 4 {
            return Err("décimales du montant : 0 à 4".into());
        }
        if !DATE_FORMATS.contains(&self.date_format.as_str()) {
            return Err(format!("format de date : {}", DATE_FORMATS.join(", ")));
        }
        if self.columns.is_empty() || self.columns.len() > 30 {
            return Err("1 à 30 colonnes".into());
        }
        for c in &self.columns {
            if c.header.chars().count() > 60 || c.header.contains(['\n', '\r']) {
                return Err("en-tête de colonne : 60 caractères maximum, une ligne".into());
            }
            match c.source.strip_prefix("literal:") {
                Some(v) if v.chars().count() <= 40 && !v.contains(['\n', '\r']) => {}
                Some(_) => return Err("valeur fixe : 40 caractères maximum, une ligne".into()),
                None if SOURCES.contains(&c.source.as_str()) => {}
                None => {
                    return Err(format!(
                        "source inconnue « {} » (disponibles : {}, literal:texte)",
                        c.source,
                        SOURCES.join(", ")
                    ));
                }
            }
        }
        for m in self.only_methods.iter().chain(self.method_labels.keys()) {
            if !METHODS.contains(&m.as_str()) {
                return Err(format!("mode inconnu « {m} »"));
            }
        }
        if self.method_labels.values().any(|v| v.chars().count() > 20) {
            return Err("libellé de mode : 20 caractères maximum".into());
        }
        let f = &self.filename;
        let ok_chars = f
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-{}".contains(c));
        let without = f.replace("{period}", "").replace("{template}", "");
        if !ok_chars || f.len() > 80 || without.contains(['{', '}']) || f.is_empty() {
            return Err(
                "nom de fichier : lettres, chiffres, . _ - et {period} / {template}".into(),
            );
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportConfig {
    #[serde(default = "comma")]
    pub delimiter: String,
    #[serde(default = "yes")]
    pub has_header: bool,
    /// Colonne source de chaque champ : nom d'en-tête (texte) ou position (entier, à partir de 1).
    pub columns: BTreeMap<String, Value>,
    /// Libellés du fichier → mode (`bank`, `mobile_money`, `cash`).
    #[serde(default)]
    pub method_map: BTreeMap<String, String>,
    pub default_method: Option<String>,
    pub default_provider: Option<String>,
}

const IMPORT_FIELDS: [&str; 5] = ["matricule", "method", "provider", "account", "holder_name"];

impl ImportConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !DELIMITERS.contains(&self.delimiter.as_str()) {
            return Err("séparateur : « , », « ; », tabulation ou « | »".into());
        }
        for (k, v) in &self.columns {
            if !IMPORT_FIELDS.contains(&k.as_str()) {
                return Err(format!(
                    "champ inconnu « {k} » (disponibles : {})",
                    IMPORT_FIELDS.join(", ")
                ));
            }
            let ok = match v {
                Value::String(s) => !s.trim().is_empty() && s.chars().count() <= 60,
                Value::Number(n) => n.as_u64().is_some_and(|n| (1..=100).contains(&n)),
                _ => false,
            };
            if !ok {
                return Err(format!(
                    "colonne de « {k} » : nom d'en-tête ou position (1 à 100)"
                ));
            }
            if !self.has_header && v.is_string() {
                return Err(
                    "sans ligne d'en-tête, les colonnes se désignent par leur position".into(),
                );
            }
        }
        if !self.columns.contains_key("matricule") || !self.columns.contains_key("account") {
            return Err("les colonnes « matricule » et « account » sont obligatoires".into());
        }
        if !self.columns.contains_key("method") && self.default_method.is_none() {
            return Err("indiquer la colonne « method » ou un mode par défaut".into());
        }
        for m in self.method_map.values().chain(self.default_method.iter()) {
            if !METHODS.contains(&m.as_str()) {
                return Err(format!("mode inconnu « {m} »"));
            }
        }
        if !self.columns.contains_key("provider") && self.default_provider.is_none() {
            return Err(
                "indiquer la colonne « provider » ou une banque/un opérateur par défaut".into(),
            );
        }
        Ok(())
    }
}

// ---------- Export ----------

pub struct ExportRow<'a> {
    pub n: usize,
    pub matricule: &'a str,
    pub employee_name: &'a str,
    pub method: &'a str,
    pub provider: &'a str,
    pub account: &'a str,
    pub holder_name: &'a str,
    pub net: Decimal,
}

fn last_day(period: &str) -> Option<NaiveDate> {
    let first = crate::backpay::parse_month(period)?;
    let next = first.checked_add_months(chrono::Months::new(1))?;
    next.pred_opt()
}

fn cell(v: &str, delimiter: &str, protect: bool) -> String {
    let mut v = v.to_string();
    // Protection contre l'injection de formules dans Excel/LibreOffice.
    if protect && v.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        v.insert(0, '\'');
    }
    if v.contains(delimiter) || v.contains(['"', '\n', '\r']) {
        format!("\"{}\"", v.replace('"', "\"\""))
    } else {
        v
    }
}

pub fn format_amount(v: Decimal, decimals: u32, sep: &str) -> String {
    let r = v.round_dp_with_strategy(
        decimals,
        rust_decimal::RoundingStrategy::MidpointAwayFromZero,
    );
    let s = format!("{:.*}", decimals as usize, r);
    if sep == "." { s } else { s.replace('.', sep) }
}

pub struct Rendered {
    pub file_name: String,
    pub text: String,
    pub orders: usize,
    pub total: Decimal,
    pub skipped_no_details: usize,
    pub skipped_by_method: usize,
}

pub fn render_export(cfg: &ExportConfig, template_name: &str, o: &Orders) -> Rendered {
    let nl = if cfg.crlf { "\r\n" } else { "\n" };
    let d = cfg.delimiter.as_str();
    let mut text = String::new();
    if cfg.header {
        text.push_str(
            &cfg.columns
                .iter()
                .map(|c| cell(&c.header, d, false))
                .collect::<Vec<_>>()
                .join(d),
        );
        text.push_str(nl);
    }
    let period_end = last_day(&o.period)
        .map(|x| x.format(&cfg.date_format).to_string())
        .unwrap_or_default();
    let (mut n, mut total, mut no_details, mut by_method) = (0usize, Decimal::ZERO, 0usize, 0usize);
    for r in &o.rows {
        let Some(method) = &r.method else {
            no_details += 1;
            continue;
        };
        if !cfg.only_methods.is_empty() && !cfg.only_methods.contains(method) {
            by_method += 1;
            continue;
        }
        n += 1;
        total += r.net;
        let account = r
            .account
            .as_deref()
            .map(payments::export_account)
            .unwrap_or_default();
        let label = cfg
            .method_labels
            .get(method)
            .cloned()
            .unwrap_or_else(|| method.clone());
        let row = ExportRow {
            n,
            matricule: &r.matricule,
            employee_name: &r.employee_name,
            method: &label,
            provider: r.provider.as_deref().unwrap_or(""),
            account: &account,
            holder_name: r.holder_name.as_deref().unwrap_or(&r.employee_name),
            net: r.net,
        };
        let cells: Vec<String> = cfg
            .columns
            .iter()
            .map(|c| match c.source.as_str() {
                "matricule" => cell(row.matricule, d, true),
                "employee_name" => cell(row.employee_name, d, true),
                "method" => cell(row.method, d, true),
                "provider" => cell(row.provider, d, true),
                "account" => cell(row.account, d, true),
                "holder_name" => cell(row.holder_name, d, true),
                "net" => cell(
                    &format_amount(row.net, cfg.amount_decimals, &cfg.decimal_separator),
                    d,
                    false,
                ),
                "currency" => cell(&o.currency, d, true),
                "reference" => cell(&format!("PAIE-{}-{}", o.period, row.matricule), d, true),
                "period" => cell(&o.period, d, false),
                "period_end" => cell(&period_end, d, false),
                "row_number" => row.n.to_string(),
                lit => cell(lit.strip_prefix("literal:").unwrap_or(""), d, true),
            })
            .collect();
        text.push_str(&cells.join(d));
        text.push_str(nl);
    }
    let safe_template: String = template_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let file_name = cfg
        .filename
        .replace("{period}", &o.period)
        .replace("{template}", &safe_template);
    Rendered {
        file_name,
        text: if cfg.bom {
            format!("\u{feff}{text}")
        } else {
            text
        },
        orders: n,
        total,
        skipped_no_details: no_details,
        skipped_by_method: by_method,
    }
}

// ---------- Import ----------

/// Découpe une ligne CSV avec guillemets ; les champs sur plusieurs lignes ne sont pas pris en charge.
pub fn split_line(line: &str, delimiter: char) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == delimiter && !quoted => out.push(std::mem::take(&mut cur).trim().to_string()),
            c => cur.push(c),
        }
    }
    out.push(cur.trim().to_string());
    out
}

#[derive(Debug, PartialEq)]
pub struct ImportLine {
    pub line: usize,
    pub matricule: String,
    pub method: String,
    pub provider: String,
    pub account: Option<String>,
    pub holder_name: Option<String>,
}

/// Lignes valides et erreurs (numéro de ligne, message).
pub type Parsed = (Vec<ImportLine>, Vec<(usize, String)>);

pub fn parse_import(cfg: &ImportConfig, csv: &str) -> Result<Parsed, String> {
    let delim = cfg.delimiter.chars().next().unwrap_or(',');
    let mut lines = csv.trim_start_matches('\u{feff}').lines().enumerate();
    let mut header: Vec<String> = vec![];
    if cfg.has_header {
        let (_, h) = lines.next().ok_or("fichier vide")?;
        header = split_line(h, delim);
    }
    let pos = |name: &str| -> Result<usize, String> {
        match &cfg.columns[name] {
            Value::Number(n) => Ok(n.as_u64().unwrap_or(1) as usize - 1),
            Value::String(s) => header
                .iter()
                .position(|h| h.eq_ignore_ascii_case(s))
                .ok_or_else(|| format!("colonne « {s} » absente de l'en-tête du fichier")),
            _ => Err("colonne invalide".into()),
        }
    };
    let idx = |name: &str| {
        cfg.columns
            .contains_key(name)
            .then(|| pos(name))
            .transpose()
    };
    let (i_mat, i_acc) = (pos("matricule")?, pos("account")?);
    let (i_method, i_prov, i_holder) = (idx("method")?, idx("provider")?, idx("holder_name")?);
    let (mut ok, mut errs) = (vec![], vec![]);
    for (n, raw) in lines {
        if raw.trim().is_empty() {
            continue;
        }
        let f = split_line(raw, delim);
        let get = |i: usize| {
            f.get(i)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };
        let line = n + 1;
        let Some(matricule) = get(i_mat) else {
            errs.push((line, "matricule manquant".into()));
            continue;
        };
        let method = match i_method.and_then(get) {
            Some(label) => match cfg
                .method_map
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(&label))
                .map(|(_, v)| v.clone())
                .or_else(|| METHODS.contains(&label.as_str()).then(|| label.clone()))
            {
                Some(m) => m,
                None => {
                    errs.push((line, format!("mode « {label} » non reconnu par le modèle")));
                    continue;
                }
            },
            None => match &cfg.default_method {
                Some(m) => m.clone(),
                None => {
                    errs.push((line, "mode de paiement manquant".into()));
                    continue;
                }
            },
        };
        let provider = i_prov
            .and_then(get)
            .or_else(|| cfg.default_provider.clone());
        let account = get(i_acc);
        ok.push(ImportLine {
            line,
            matricule,
            method,
            provider: provider.unwrap_or_default(),
            account,
            holder_name: i_holder.and_then(get),
        });
    }
    Ok((ok, errs))
}

// ---------- API ----------

#[derive(Serialize, sqlx::FromRow)]
struct TemplateDto {
    id: Uuid,
    name: String,
    version: i32,
    direction: String,
    provider_kind: String,
    provider_name: Option<String>,
    config: Value,
    created_at: DateTime<Utc>,
    archived_at: Option<DateTime<Utc>>,
}

const COLS: &str =
    "id, name, version, direction, provider_kind, provider_name, config, created_at, archived_at";

#[derive(Deserialize)]
struct ListQuery {
    direction: Option<String>,
    #[serde(default)]
    include_archived: bool,
}

async fn list(
    State(s): State<AppState>,
    auth: Auth,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<TemplateDto>>> {
    let t = auth.require(Permission::CompensationRead)?;
    let rows = sqlx::query_as(&format!(
        "SELECT {COLS} FROM payment_templates WHERE tenant_id = $1 AND ($2::text IS NULL OR direction = $2)
         AND ($3 OR archived_at IS NULL) ORDER BY direction, name, version DESC"
    ))
    .bind(t.tenant_id)
    .bind(q.direction)
    .bind(q.include_archived)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct NewTemplate {
    name: String,
    direction: String,
    provider_kind: String,
    provider_name: Option<String>,
    config: Value,
}

async fn create(
    State(s): State<AppState>,
    auth: Auth,
    Json(b): Json<NewTemplate>,
) -> AppResult<(StatusCode, Json<TemplateDto>)> {
    let t = auth.require(Permission::CompensationManage)?;
    let name = b.name.trim();
    ensure(
        !name.is_empty() && name.chars().count() <= 80,
        "nom requis (80 caractères maximum)",
    )?;
    ensure(
        ["bank", "mobile_money", "generic"].contains(&b.provider_kind.as_str()),
        "type d'établissement : bank, mobile_money ou generic",
    )?;
    let normalized = match b.direction.as_str() {
        "export" => {
            let c: ExportConfig = serde_json::from_value(b.config)
                .map_err(|e| AppError::Validation(format!("modèle d'export invalide : {e}")))?;
            c.validate().map_err(AppError::Validation)?;
            serde_json::to_value(c)
        }
        "import" => {
            let c: ImportConfig = serde_json::from_value(b.config)
                .map_err(|e| AppError::Validation(format!("modèle d'import invalide : {e}")))?;
            c.validate().map_err(AppError::Validation)?;
            serde_json::to_value(c)
        }
        _ => return Err(AppError::Validation("direction : export ou import".into())),
    }
    .map_err(|e| AppError::Internal(e.into()))?;
    let mut tx = s.db.begin().await?;
    let (next,): (i32,) = sqlx::query_as(
        "SELECT COALESCE(max(version), 0) + 1 FROM payment_templates WHERE tenant_id = $1 AND direction = $2 AND name = $3",
    )
    .bind(t.tenant_id)
    .bind(&b.direction)
    .bind(name)
    .fetch_one(&mut *tx)
    .await?;
    let row: TemplateDto = sqlx::query_as(&format!(
        "INSERT INTO payment_templates (tenant_id, name, version, direction, provider_kind, provider_name, config, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING {COLS}"
    ))
    .bind(t.tenant_id)
    .bind(name)
    .bind(next)
    .bind(&b.direction)
    .bind(&b.provider_kind)
    .bind(b.provider_name.as_deref().map(str::trim).filter(|v| !v.is_empty()))
    .bind(normalized)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    audit::record(
        &mut *tx,
        Some(t.tenant_id),
        Some(auth.user_id),
        "payment_template.create",
        "payment_template",
        Some(row.id.to_string()),
        json!({"name": name, "version": next, "direction": b.direction}),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn archive(
    State(s): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let t = auth.require(Permission::CompensationManage)?;
    let done = sqlx::query("UPDATE payment_templates SET archived_at = now() WHERE id = $1 AND tenant_id = $2 AND archived_at IS NULL")
        .bind(id)
        .bind(t.tenant_id)
        .execute(&s.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    audit::record(
        &s.db,
        Some(t.tenant_id),
        Some(auth.user_id),
        "payment_template.archive",
        "payment_template",
        Some(id.to_string()),
        json!({}),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn load_export(
    s: &AppState,
    tenant: Uuid,
    id: Uuid,
) -> AppResult<(String, ExportConfig)> {
    let r: (String, Value) = sqlx::query_as(
        "SELECT name || ' v' || version, config FROM payment_templates
         WHERE id = $1 AND tenant_id = $2 AND direction = 'export' AND archived_at IS NULL",
    )
    .bind(id)
    .bind(tenant)
    .fetch_optional(&s.db)
    .await?
    .ok_or(AppError::NotFound)?;
    let cfg = serde_json::from_value(r.1).map_err(|e| AppError::Internal(e.into()))?;
    Ok((r.0, cfg))
}

#[derive(Deserialize)]
struct ImportBody {
    template_id: Uuid,
    csv: String,
    effective_from: NaiveDate,
    #[serde(default)]
    dry_run: bool,
}

#[derive(Serialize)]
struct ImportLineDto {
    line: usize,
    matricule: String,
    method: String,
    provider: String,
    account_masked: Option<String>,
}

#[derive(Serialize)]
struct ImportResult {
    dry_run: bool,
    imported: usize,
    errors: Vec<ImportError>,
    preview: Vec<ImportLineDto>,
}

#[derive(Serialize)]
struct ImportError {
    line: usize,
    message: String,
}

async fn import(
    State(s): State<AppState>,
    auth: Auth,
    Json(b): Json<ImportBody>,
) -> AppResult<Json<ImportResult>> {
    let t = auth.require(Permission::CompensationManage)?;
    ensure(
        b.csv.len() <= 1_000_000,
        "fichier trop volumineux (1 Mo maximum)",
    )?;
    ensure(b.csv.lines().count() <= 5001, "5 000 lignes maximum")?;
    let (_, cfg): (String, ImportConfig) = {
        let r: (String, Value) = sqlx::query_as(
            "SELECT name, config FROM payment_templates WHERE id = $1 AND tenant_id = $2 AND direction = 'import' AND archived_at IS NULL",
        )
        .bind(b.template_id)
        .bind(t.tenant_id)
        .fetch_optional(&s.db)
        .await?
        .ok_or(AppError::NotFound)?;
        (
            r.0,
            serde_json::from_value(r.1).map_err(|e| AppError::Internal(e.into()))?,
        )
    };
    let (lines, mut errs) = parse_import(&cfg, &b.csv).map_err(AppError::Validation)?;
    let mut errors: Vec<ImportError> = errs
        .drain(..)
        .map(|(line, message)| ImportError { line, message })
        .collect();
    let mut valid = Vec::new();
    for l in lines {
        if let Err(m) =
            payments::validate_details(&l.method, Some(l.provider.as_str()), l.account.as_deref())
        {
            errors.push(ImportError {
                line: l.line,
                message: m,
            });
            continue;
        }
        let emp: Option<(Uuid,)> =
            sqlx::query_as("SELECT id FROM employees WHERE tenant_id = $1 AND matricule = $2")
                .bind(t.tenant_id)
                .bind(&l.matricule)
                .fetch_optional(&s.db)
                .await?;
        match emp {
            Some((id,)) => valid.push((id, l)),
            None => errors.push(ImportError {
                line: l.line,
                message: format!("matricule « {} » inconnu", l.matricule),
            }),
        }
    }
    errors.sort_by_key(|e| e.line);
    let preview = valid
        .iter()
        .take(50)
        .map(|(_, l)| ImportLineDto {
            line: l.line,
            matricule: l.matricule.clone(),
            method: l.method.clone(),
            provider: l.provider.clone(),
            account_masked: l.account.as_deref().map(payments::mask),
        })
        .collect();
    // Tout ou rien : une seule erreur empêche l'import réel (le fichier est à corriger).
    if !b.dry_run && errors.is_empty() {
        let mut tx = s.db.begin().await?;
        for (emp, l) in &valid {
            sqlx::query(
                "INSERT INTO employee_payment_details (tenant_id, employee_id, method, provider, account, holder_name, effective_from, created_by)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
                 ON CONFLICT (employee_id, effective_from) DO UPDATE
                   SET method = EXCLUDED.method, provider = EXCLUDED.provider, account = EXCLUDED.account,
                       holder_name = EXCLUDED.holder_name, created_by = EXCLUDED.created_by",
            )
            .bind(t.tenant_id)
            .bind(emp)
            .bind(&l.method)
            .bind((l.method != "cash").then_some(&l.provider))
            .bind(&l.account)
            .bind(&l.holder_name)
            .bind(b.effective_from)
            .bind(auth.user_id)
            .execute(&mut *tx)
            .await?;
        }
        audit::record(
            &mut *tx,
            Some(t.tenant_id),
            Some(auth.user_id),
            "payment_details.import",
            "payment_template",
            Some(b.template_id.to_string()),
            json!({"imported": valid.len(), "effective_from": b.effective_from}),
        )
        .await?;
        tx.commit().await?;
    }
    Ok(Json(ImportResult {
        dry_run: b.dry_run,
        imported: if !b.dry_run && errors.is_empty() {
            valid.len()
        } else {
            0
        },
        errors,
        preview,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::payments::{Orders, PayRow};

    fn orders() -> Orders {
        let row = |m: &str, method: Option<&str>, acc: Option<&str>, net: i64| PayRow {
            employee_id: Uuid::nil(),
            matricule: m.into(),
            employee_name: "Alice Test".into(),
            net: Decimal::new(net, 2),
            method: method.map(String::from),
            provider: Some("Opérateur X".into()),
            account: acc.map(String::from),
            holder_name: None,
        };
        Orders {
            currency: "CDF".into(),
            period: "2026-02".into(),
            rows: vec![
                row(
                    "E1",
                    Some("mobile_money"),
                    Some("+243 81 234 5678"),
                    1_234_567,
                ),
                row("E2", Some("bank"), Some("CD12 34"), 50_000),
                row("E3", None, None, 10_000),
            ],
        }
    }

    #[test]
    fn export_is_fully_configurable() {
        let cfg: ExportConfig = serde_json::from_value(json!({
            "delimiter": ";", "decimal_separator": ",", "amount_decimals": 0, "bom": false, "crlf": true,
            "only_methods": ["mobile_money"], "method_labels": {"mobile_money": "MM"},
            "date_format": "%Y%m%d", "filename": "MM-{template}-{period}.txt",
            "columns": [
                {"header": "Tel", "source": "account"}, {"header": "Mt", "source": "net"},
                {"header": "Date", "source": "period_end"}, {"header": "Type", "source": "method"},
                {"header": "N", "source": "row_number"}, {"header": "Fixe", "source": "literal:=SOMME"}
            ]
        }))
        .unwrap();
        cfg.validate().unwrap();
        let r = render_export(&cfg, "Operateur X v1", &orders());
        assert_eq!(r.file_name, "MM-Operateur-X-v1-2026-02.txt");
        assert_eq!(r.orders, 1);
        assert_eq!(r.skipped_no_details, 1);
        assert_eq!(r.skipped_by_method, 1);
        assert_eq!(
            r.text,
            "Tel;Mt;Date;Type;N;Fixe\r\n243812345678;12346;20260228;MM;1;'=SOMME\r\n"
        );
    }

    #[test]
    fn export_validation_rejects_unsafe_or_unknown_settings() {
        let base = |patch: Value| {
            let mut v = json!({"columns": [{"header": "A", "source": "matricule"}]});
            v.as_object_mut()
                .unwrap()
                .extend(patch.as_object().unwrap().clone());
            serde_json::from_value::<ExportConfig>(v)
                .unwrap()
                .validate()
        };
        assert!(base(json!({})).is_ok());
        assert!(base(json!({"delimiter": "x"})).is_err());
        assert!(base(json!({"delimiter": ",", "decimal_separator": ","})).is_err());
        assert!(base(json!({"filename": "../etc/passwd"})).is_err());
        assert!(base(json!({"filename": "{x}.csv"})).is_err());
        assert!(base(json!({"date_format": "%s"})).is_err());
        assert!(base(json!({"only_methods": ["crypto"]})).is_err());
        assert!(base(json!({"columns": [{"header": "A", "source": "salaire_base"}]})).is_err());
        assert!(base(json!({"columns": []})).is_err());
    }

    #[test]
    fn amounts_use_the_configured_format() {
        assert_eq!(format_amount(Decimal::new(123456, 2), 2, ","), "1234,56");
        assert_eq!(format_amount(Decimal::new(125, 2), 0, "."), "1");
        assert_eq!(format_amount(Decimal::new(150, 2), 0, "."), "2");
    }

    #[test]
    fn generic_template_keeps_the_default_columns() {
        let g = ExportConfig::generic();
        g.validate().unwrap();
        let r = render_export(&g, "generic", &orders());
        assert!(r.text.starts_with("\u{feff}Matricule,Nom,Mode"));
        assert_eq!(r.orders, 2);
    }

    #[test]
    fn import_maps_columns_by_name_or_position_and_labels() {
        let cfg: ImportConfig = serde_json::from_value(json!({
            "delimiter": ";", "has_header": true,
            "columns": {"matricule": "Matr", "account": "IBAN", "method": "Type", "holder_name": 4},
            "method_map": {"VIR": "bank", "MM": "mobile_money"}, "default_provider": "Banque Y"
        }))
        .unwrap();
        cfg.validate().unwrap();
        let (ok, errs) = parse_import(
            &cfg,
            "Matr;IBAN;Type;Nom\nE1;CD12 3456;VIR;\"Doe; John\"\nE2;0812345;XX;\n;1;VIR;\nE4;0899;mm;",
        )
        .unwrap();
        assert_eq!(ok.len(), 2);
        assert_eq!(ok[0].method, "bank");
        assert_eq!(ok[0].holder_name.as_deref(), Some("Doe; John"));
        assert_eq!(ok[0].provider, "Banque Y");
        assert_eq!(ok[1].method, "mobile_money");
        assert_eq!(errs.len(), 2);
        assert!(errs[0].1.contains("non reconnu") && errs[1].1.contains("matricule"));
        // Colonne absente de l'en-tête : erreur de fichier.
        assert!(parse_import(&cfg, "A;B\n1;2").is_err());
    }

    #[test]
    fn import_config_requires_core_columns() {
        let bad = |v: Value| {
            serde_json::from_value::<ImportConfig>(v)
                .unwrap()
                .validate()
        };
        assert!(bad(json!({"columns": {"matricule": "M"}, "default_method": "bank"})).is_err());
        assert!(bad(json!({"has_header": false, "columns": {"matricule": "M", "account": 2}, "default_method": "bank", "default_provider": "B"})).is_err());
        assert!(bad(json!({"columns": {"matricule": "M", "account": "A", "salaire": "S"}, "default_method": "bank", "default_provider": "B"})).is_err());
    }
}
