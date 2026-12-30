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

## Jeu de données volumineux

`seed-demo` crée une société de six personnes. Pour tester les listes paginées, la paie, les rapports ou les temps de réponse avec un effectif réaliste, `seed-bulk` génère une seconde société, `volume`, dans la même base :

```bash
cargo run -- seed-bulk 1000    # 1 à 5000 employés, 800 par défaut
```

La commande refuse de s'exécuter si la société existe déjà. Sur une base vide, 1000 employés sont créés en une à deux secondes. Tout est fictif.

| Donnée | Contenu |
|---|---|
| Organisation | 6 sites, 9 départements (dont un sous-département), 11 postes |
| Hiérarchie | 1 direction, un chef par département, environ un chef d'équipe pour 12 personnes, le reste des agents rattachés à un chef d'équipe |
| Statuts | environ 92 % actifs, 3 % en congé, 2 % suspendus, 3 % sortis |
| Contrats | un par personne : CDI (75 %), CDD, journalier, stage ; les CDD finissent dans les 18 mois pour alimenter les alertes ; contrats des sortis terminés |
| Rémunération | salaire d'embauche par poste, avec une augmentation pour un tiers des anciens ; personnes à charge pour 70 % |
| Congés | solde 2026, demandes approuvées et en attente |
| Pointage | 10 derniers jours ouvrés pour 60 % des actifs |
| Paie | jeu de règles démo fictif : une simulation est possible, jamais une validation |
| Formation | 5 cours, 15 sessions passées et à venir, des inscriptions dans tous les états |

Comptes (mot de passe `Demo-Passw0rd-2026`) : `rh@volume.test`, `paie1@volume.test`, `paie2@volume.test`, `audit@volume.test`, `manager1@volume.test`, `manager2@volume.test`, `employe@volume.test`. Les deux managers sont liés aux deux premiers chefs de département ; `employe@volume.test` est lié à un agent.

Le générateur est déterministe (même nombre d'employés, mêmes personnes). Les dates qui dépendent d'aujourd'hui (fin des CDD, pointages, sessions de formation) suivent le jour d'exécution. Pour repartir de zéro, recréez la base : il n'y a pas de commande de suppression.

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
