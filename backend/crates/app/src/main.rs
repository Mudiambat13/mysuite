use anyhow::{Context, Result};
use mysuite_app::{auth::password, build_router, config::Config, seed, seed_bulk, state::AppState};
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn")),
        )
        .json()
        .init();

    let config = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await
        .context("connexion PostgreSQL impossible")?;

    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("migrate") => {
            sqlx::migrate!("../../migrations").run(&pool).await?;
            println!("migrations appliquées");
        }
        Some("rotate-mfa-key") => {
            // Arrêter l'API avant : MFA_ENCRYPTION_KEY = clé actuelle, MFA_ENCRYPTION_KEY_NEW = nouvelle clé.
            let old = config
                .mfa_key
                .context("MFA_ENCRYPTION_KEY (clé actuelle) requise")?;
            let new =
                Config::parse_key_value(std::env::var("MFA_ENCRYPTION_KEY_NEW").ok().as_deref())?
                    .context("MFA_ENCRYPTION_KEY_NEW (nouvelle clé) requise")?;
            let n = mysuite_app::auth::mfa::rotate_key(&pool, &old, &new).await?;
            println!(
                "{n} secret(s) MFA rechiffré(s) ; remplacer MFA_ENCRYPTION_KEY par la nouvelle clé puis redémarrer"
            );
        }
        Some("migrate-documents-to-s3") => {
            // Nécessite STORAGE_BACKEND=s3 et les variables S3_* ; `--dry-run` compte sans rien écrire.
            let blob = mysuite_app::blob::S3Config::from_env()?
                .context("stockage objet non configuré (STORAGE_BACKEND=s3 et variables S3_*)")?;
            let blob = mysuite_app::blob::BlobStore::new(&blob)?;
            let dry = args.iter().any(|a| a == "--dry-run");
            let (n, failed) =
                mysuite_app::documents::migrate_to_object_storage(&pool, &blob, dry).await?;
            println!(
                "{n} pièce(s) {} ; {failed} en échec",
                if dry { "à migrer" } else { "migrée(s)" }
            );
            if failed > 0 {
                std::process::exit(1);
            }
        }
        Some("create-admin") => {
            // Administrateur plateforme. Mot de passe lu depuis l'environnement (jamais en argument).
            let email = args
                .get(2)
                .context("usage : mysuite create-admin <email> <nom complet>")?
                .to_lowercase();
            let name = args
                .get(3)
                .context("usage : mysuite create-admin <email> <nom complet>")?;
            let pwd = std::env::var("MYSUITE_ADMIN_PASSWORD")
                .context("variable MYSUITE_ADMIN_PASSWORD requise")?;
            password::validate_strength(&pwd).map_err(anyhow::Error::msg)?;
            sqlx::migrate!("../../migrations").run(&pool).await?;
            sqlx::query("INSERT INTO users (email, password_hash, full_name, is_platform_admin) VALUES ($1,$2,$3,TRUE)
                         ON CONFLICT (email) DO UPDATE SET is_platform_admin = TRUE")
                .bind(&email).bind(password::hash(&pwd)?).bind(name).execute(&pool).await?;
            println!("administrateur plateforme prêt : {email}");
        }
        Some("seed-bulk") => {
            let n: usize = match args.get(2) {
                Some(v) => v
                    .parse()
                    .context("usage : mysuite seed-bulk [nombre d'employés, 1 à 5000]")?,
                None => 800,
            };
            sqlx::migrate!("../../migrations").run(&pool).await?;
            seed_bulk::run(&pool, n).await?;
            println!("{n} employés FICTIFS créés (société « volume »)");
        }
        Some("seed-demo") => {
            sqlx::migrate!("../../migrations").run(&pool).await?;
            seed::demo(&pool).await?;
            println!("données de démonstration FICTIVES créées (société « demo »)");
        }
        _ => {
            if config.run_migrations {
                sqlx::migrate!("../../migrations").run(&pool).await?;
            }
            let addr = config.bind_addr.clone();
            let app = build_router(AppState::new(pool, config));
            let listener = tokio::net::TcpListener::bind(&addr).await?;
            tracing::info!(%addr, "MySuite API démarrée");
            axum::serve(listener, app)
                .with_graceful_shutdown(shutdown())
                .await?;
        }
    }
    Ok(())
}

async fn shutdown() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("arrêt demandé");
}
