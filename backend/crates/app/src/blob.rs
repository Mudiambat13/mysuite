//! Stockage des pièces dans un service compatible S3 (AWS S3, MinIO, Ceph…), en option.
//!
//! Par défaut (`STORAGE_BACKEND` absent ou `db`) les pièces restent en base. Avec `s3`, le contenu va dans le
//! bucket et la base ne garde que les métadonnées et la clé d'objet. Les téléchargements passent toujours par
//! l'API (droits, isolation par société et audit appliqués) : aucune URL de bucket n'est jamais donnée au
//! navigateur. Les clés sont `{société}/{document}`, générées par le serveur, jamais fournies par l'utilisateur.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const SIGN_TTL: Duration = Duration::from_secs(120);

#[derive(Clone)]
pub struct S3Config {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
    /// `true` (défaut) : `https://hôte/bucket/clé` (MinIO) ; `false` : `https://bucket.hôte/clé` (AWS).
    pub path_style: bool,
}

impl std::fmt::Debug for S3Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("S3Config")
            .field("endpoint", &self.endpoint)
            .field("bucket", &self.bucket)
            .field("region", &self.region)
            .field("access_key", &"***")
            .field("secret_key", &"***")
            .field("path_style", &self.path_style)
            .finish()
    }
}

impl S3Config {
    /// `STORAGE_BACKEND=s3` active le stockage objet ; toute autre valeur (ou rien) = base de données.
    pub fn from_env() -> Result<Option<Self>> {
        let backend = std::env::var("STORAGE_BACKEND").unwrap_or_default();
        match backend.as_str() {
            "" | "db" => Ok(None),
            "s3" => {
                let get = |n: &str| {
                    std::env::var(n)
                        .ok()
                        .filter(|v| !v.is_empty())
                        .with_context(|| format!("{n} manquante (STORAGE_BACKEND=s3)"))
                };
                let c = Self {
                    endpoint: get("S3_ENDPOINT")?,
                    bucket: get("S3_BUCKET")?,
                    region: std::env::var("S3_REGION").unwrap_or_else(|_| "us-east-1".into()),
                    access_key: get("S3_ACCESS_KEY")?,
                    secret_key: get("S3_SECRET_KEY")?,
                    path_style: !matches!(
                        std::env::var("S3_PATH_STYLE").as_deref(),
                        Ok("0" | "false" | "FALSE" | "no")
                    ),
                };
                c.validate()?;
                Ok(Some(c))
            }
            autre => bail!("STORAGE_BACKEND inconnu : « {autre} » (valeurs : db, s3)"),
        }
    }

    pub fn validate(&self) -> Result<()> {
        let u = self
            .endpoint
            .parse::<url::Url>()
            .context("S3_ENDPOINT n'est pas une URL valide")?;
        if !matches!(u.scheme(), "http" | "https") || u.host_str().is_none() {
            bail!("S3_ENDPOINT doit être une URL http(s) avec un hôte");
        }
        if self.bucket.is_empty() || self.bucket.contains('/') {
            bail!("S3_BUCKET invalide");
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct BlobStore {
    bucket: Bucket,
    creds: Credentials,
    http: reqwest::Client,
}

/// Clé d'objet d'une pièce : générée par le serveur à partir d'identifiants.
pub fn object_key(tenant: Uuid, doc: Uuid) -> String {
    format!("{tenant}/{doc}")
}

impl BlobStore {
    pub fn new(c: &S3Config) -> Result<Self> {
        c.validate()?;
        let style = if c.path_style {
            UrlStyle::Path
        } else {
            UrlStyle::VirtualHost
        };
        let bucket = Bucket::new(
            c.endpoint.parse()?,
            style,
            c.bucket.clone(),
            c.region.clone(),
        )
        .map_err(|e| anyhow::anyhow!("bucket S3 : {e}"))?;
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self {
            bucket,
            creds: Credentials::new(c.access_key.clone(), c.secret_key.clone()),
            http,
        })
    }

    pub async fn put(&self, key: &str, content_type: &str, data: Vec<u8>) -> Result<()> {
        let mut a = self.bucket.put_object(Some(&self.creds), key);
        a.headers_mut().insert("content-type", content_type);
        let r = self
            .http
            .put(a.sign(SIGN_TTL))
            .header("content-type", content_type)
            .body(data)
            .send()
            .await
            .context("envoi vers le stockage objet")?;
        if !r.status().is_success() {
            bail!(
                "le stockage objet a refusé l'écriture (HTTP {})",
                r.status()
            );
        }
        Ok(())
    }

    /// Lit l'objet et vérifie son empreinte SHA-256 (conservée en base) : toute altération est refusée.
    pub async fn get(&self, key: &str, expected_sha256: &str) -> Result<Vec<u8>> {
        let a = self.bucket.get_object(Some(&self.creds), key);
        let r = self
            .http
            .get(a.sign(SIGN_TTL))
            .send()
            .await
            .context("lecture du stockage objet")?;
        if !r.status().is_success() {
            bail!(
                "le stockage objet a refusé la lecture (HTTP {})",
                r.status()
            );
        }
        let bytes = r.bytes().await?.to_vec();
        if hex::encode(Sha256::digest(&bytes)) != expected_sha256 {
            bail!("empreinte SHA-256 de la pièce incorrecte : objet altéré ou remplacé");
        }
        Ok(bytes)
    }

    pub async fn delete(&self, key: &str) -> Result<()> {
        let a = self.bucket.delete_object(Some(&self.creds), key);
        let r = self.http.delete(a.sign(SIGN_TTL)).send().await?;
        if !r.status().is_success() && r.status().as_u16() != 404 {
            bail!(
                "le stockage objet a refusé la suppression (HTTP {})",
                r.status()
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(endpoint: &str) -> S3Config {
        S3Config {
            endpoint: endpoint.into(),
            bucket: "docs".into(),
            region: "us-east-1".into(),
            access_key: "ak".into(),
            secret_key: "super-secret".into(),
            path_style: true,
        }
    }

    #[test]
    fn config_is_validated_and_secrets_are_hidden() {
        assert!(cfg("http://minio:9000").validate().is_ok());
        assert!(cfg("ftp://x").validate().is_err());
        assert!(cfg("pas une url").validate().is_err());
        let mut c = cfg("https://s3.example.com");
        c.bucket = "a/b".into();
        assert!(c.validate().is_err());
        let dbg = format!("{:?}", cfg("https://s3.example.com"));
        assert!(
            !dbg.contains("super-secret") && !dbg.contains("\"ak\""),
            "{dbg}"
        );
    }

    #[test]
    fn keys_are_server_generated_from_ids() {
        let (t, d) = (Uuid::nil(), Uuid::nil());
        assert_eq!(object_key(t, d), format!("{t}/{d}"));
    }
}
