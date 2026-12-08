# Environnement de développement

## Prérequis

- Rust stable (`backend/rust-toolchain.toml` ajoute rustfmt et clippy). Le workspace utilise l'édition 2024.
- Node 22.12 ou plus (`frontend/.nvmrc` indique 22). La CI teste 22.12 et 24.
- PostgreSQL 16, avec un rôle autorisé à créer des bases (les tests d'intégration en créent une par test).

## Démarrer

```bash
createdb mysuite
export DATABASE_URL=postgres://mysuite:mysuite@localhost:5432/mysuite
export COOKIE_SECURE=false BIND_ADDR=127.0.0.1:8080
export MFA_ENCRYPTION_KEY=$(openssl rand -hex 32)

# API
cd backend
cargo run -- migrate
MYSUITE_ADMIN_PASSWORD='Admin-Passw0rd-2026' cargo run -- create-admin admin@exemple.test "Admin"
cargo run -- seed-demo       # facultatif, données fictives
cargo run                    # API sur http://127.0.0.1:8080

# Frontend, dans un autre terminal
cd frontend
npm ci
npm run dev                  # http://localhost:5173, /api et /health proxifiés vers :8080
```

Le mot de passe d'administrateur doit respecter les règles de force du mot de passe (12 caractères au moins, lettres et chiffres).

## Structure du dépôt

```text
backend/
  crates/shared/     rôles, permissions, pagination (aucune E/S)
  crates/payroll/    moteur de paie pur (engine.rs, rules.rs)
  crates/app/        API HTTP et accès PostgreSQL
    src/             un module par domaine (employees.rs, leave.rs, payroll.rs…)
    src/auth/        sessions, mots de passe, MFA, limitation de débit, réinitialisation
    tests/api.rs     tests d'intégration
  migrations/        SQL numéroté, appliqué dans l'ordre
frontend/src/
  features/          un dossier par fonctionnalité
  components/        composants partagés (ui.tsx, charts.tsx, Layout.tsx)
  lib/               client API, types, formats
  app/               routes et contexte d'authentification
docs/                site MkDocs
deploy/              unités systemd, sauvegarde (Fedora), configuration Prometheus
tools/               scripts Playwright de captures, docker-digests.sh
```

## Commandes utiles

| Commande | Rôle |
|---|---|
| `cargo test --workspace` | Tests du backend (`DATABASE_URL` requis) |
| `cargo run -- migrate` | Applique les migrations |
| `npm run typecheck` | Vérifie les types TypeScript |
| `npm run format` | Formate `frontend/src` avec Prettier |
| `mkdocs serve` | Prévisualise la documentation |

Les autres vérifications sont dans [Tests et qualité](tests.md).
