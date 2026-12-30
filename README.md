# MySuite

Application web de gestion des ressources humaines pour plusieurs sociétés sur une même instance : dossiers du personnel, contrats, congés, pointage, paie, notes de frais, recrutement et formation. Le backend est écrit en Rust (Axum, SQLx, PostgreSQL), le frontend en React et TypeScript.

![Tableau de bord](docs/screenshots/02-tableau-de-bord.png)

## Objectif

Le projet vise les sociétés qui calculent leur paie localement, avec des règles légales qui varient d'un pays à l'autre et changent dans le temps. MySuite ne contient donc aucun taux ni barème légal. Les règles sont saisies par la société, datées, versionnées, sourcées, puis approuvées par une seconde personne. Tant qu'un jeu de règles n'est pas approuvé, la paie reste en simulation : elle ne peut être ni validée ni clôturée, et les employés ne voient pas leurs bulletins.

Un modèle de règles pour la RDC (IRPP, CNSS, personnes à charge) est fourni en brouillon avec ses sources. Il vient de sources secondaires et doit être confirmé par un expert avant toute paie réelle. Voir [Pack paie RDC](docs/guide/paie-rdc.md).

## Fonctionnalités

- **Multi-société** : l'identifiant de société vient toujours de la session, jamais de la requête. Les clés étrangères sont composites `(id, tenant_id)`. Un utilisateur peut appartenir à plusieurs sociétés.
- **Authentification** : sessions côté serveur (jeton opaque, empreinte SHA-256 en base), mots de passe Argon2id, verrouillage après 5 échecs, MFA TOTP avec codes de secours, MFA obligatoire par société, réinitialisation par lien à usage unique (envoi par courriel si SMTP configuré).
- **Autorisations** : 6 rôles et une matrice de permissions vérifiée dans chaque handler.
- **Organisation et employés** : sites, départements, postes ; fiches, historique salarial, indemnités et retenues récurrentes, pièces jointes (en base ou S3/MinIO), coordonnées de paiement.
- **Contrats** : contrats, avenants, résiliation, alertes d'échéance et de période d'essai, génération PDF depuis des modèles de la société.
- **Congés** : types paramétrables, soldes, demandes, approbation par le responsable direct.
- **Pointage** : entrée/sortie, corrections motivées, badgeuses (API HTTP et import CSV).
- **Paie** : moteur de calcul pur en `Decimal`, jeux de règles versionnés, simulation, validation, clôture, bulletins à l'écran et en PDF, grille SMIG, prorata, conversion de devise, rappels de salaire, heures supplémentaires, avances et prêts, export des ordres de paiement.
- **Notes de frais, recrutement, formation** : voir les guides correspondants.
- **Notifications** dans l'application, et par courriel pour les utilisateurs qui l'activent.
- **Audit** : journal en ajout seul, alimenté dans la même transaction que la modification.
- **Exploitation** : métriques Prometheus sur `/metrics`, sondes `/health` et `/health/ready`, commandes de maintenance (rotation de la clé MFA, migration des pièces vers S3).

La liste de ce qui n'existe pas encore est dans [`ROADMAP.md`](ROADMAP.md).

## Technologies

| Couche | Technologies |
|---|---|
| Backend | Rust (édition 2024), Axum 0.8, SQLx 0.8 (requêtes vérifiées à l'exécution), Argon2, lettre (SMTP), rusty-s3 |
| Base de données | PostgreSQL 16, migrations SQL dans `backend/migrations/` |
| Frontend | React 19, TypeScript, Vite 6, Tailwind CSS 4, TanStack Query, React Hook Form et Zod, Recharts, i18next |
| Déploiement | Docker Compose (PostgreSQL, API, Caddy pour le frontend et le proxy) |

## Architecture

Le backend est un workspace Cargo de trois crates :

| Crate | Rôle |
|---|---|
| `crates/shared` | Rôles, permissions, pagination. Aucune entrée/sortie. |
| `crates/payroll` | Moteur de paie pur : `compute(entrées, règles)` renvoie un résultat détaillé, sans accès à la base. |
| `crates/app` | API HTTP (Axum) et accès PostgreSQL, un module par domaine. |

En production, le navigateur parle à Caddy, qui sert les fichiers statiques et relaie `/api` vers l'API. Frontend et API partagent la même origine, ce qui permet le cookie `SameSite=Strict`. Détails : [architecture](docs/architecture/overview.md).

## Prérequis

- Docker et Docker Compose pour l'installation par conteneurs.
- Pour le développement sans Docker : Rust stable (voir `backend/rust-toolchain.toml`), Node 22.12 ou plus (`frontend/.nvmrc`), PostgreSQL 16.

## Installation avec Docker

```bash
cp .env.example .env
# Éditer .env : changer les mots de passe. Générer la clé de chiffrement du MFA :
sed -i "s/^MFA_ENCRYPTION_KEY=.*/MFA_ENCRYPTION_KEY=$(openssl rand -hex 32)/" .env
docker compose up --build -d

# Administrateur de plateforme (mot de passe lu dans MYSUITE_ADMIN_PASSWORD)
docker compose exec api mysuite create-admin admin@exemple.test "Admin Plateforme"

# Facultatif, jamais en production : société de démonstration fictive
docker compose exec api mysuite seed-demo
```

L'interface répond sur <http://localhost:8081> (`HTTP_PORT`). Les migrations s'appliquent au démarrage. Pour un déploiement réel, voir [Déploiement](docs/operations/deployment.md) ; pour un essai sur un serveur Fedora à la maison, [Hébergement Fedora](docs/operations/fedora-maison.md).

Pour des essais avec un effectif réaliste, `docker compose exec api mysuite seed-bulk 1000` crée une seconde société de 1000 employés fictifs (voir [Environnement de développement](docs/developpement/environnement.md#jeu-de-donnees-volumineux)).

Avec `seed-demo`, les comptes `rh@demo.test`, `paie1@demo.test`, `paie2@demo.test`, `manager@demo.test`, `employe@demo.test` et `audit@demo.test` existent avec le mot de passe `Demo-Passw0rd-2026`.

## Configuration

Tout passe par des variables d'environnement, regroupées dans `.env.example`. Les plus importantes :

| Variable | Rôle |
|---|---|
| `DATABASE_URL` | Connexion PostgreSQL (obligatoire) |
| `COOKIE_SECURE` | `true` dès que l'accès se fait en HTTPS, donc en production |
| `MFA_ENCRYPTION_KEY` | Clé de 32 octets en hexadécimal. Sans elle, le MFA est indisponible ; la perdre invalide les secrets MFA existants |
| `SMTP_*`, `APP_BASE_URL` | Envoi de courriels (facultatif) |
| `STORAGE_BACKEND`, `S3_*` | Stockage des pièces : `db` (défaut) ou `s3` |
| `METRICS_TOKEN` | Jeton exigé sur `/metrics` (facultatif) |

Liste complète : [Configuration](docs/demarrage/configuration.md).

## Développement sans Docker

```bash
createdb mysuite
export DATABASE_URL=postgres://mysuite:mysuite@localhost:5432/mysuite
export COOKIE_SECURE=false BIND_ADDR=127.0.0.1:8080
export MFA_ENCRYPTION_KEY=$(openssl rand -hex 32)

cd backend
cargo run -- seed-demo      # facultatif
cargo run                   # API sur http://127.0.0.1:8080

cd ../frontend              # dans un autre terminal
npm ci && npm run dev       # http://127.0.0.1:5173, /api proxifié vers :8080
```

## Tests

```bash
cd backend
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --workspace

cd ../frontend
npm run lint && npm run typecheck && npm test && npm run build
```

Les tests d'intégration du backend utilisent `sqlx::test`, qui crée une base PostgreSQL éphémère par test : `DATABASE_URL` doit être défini et le rôle doit pouvoir créer des bases. Un test de stockage S3 ne s'exécute que si `S3_TEST_ENDPOINT` et les variables associées sont définies ; la CI le lance contre un faux S3 (moto). Voir [Tests et qualité](docs/developpement/tests.md).

## Documentation

Le site MkDocs se trouve dans [`docs/`](docs/index.md) : guides utilisateur, règles métier, référence de l'API, sécurité, exploitation, développement. Il se prévisualise avec `mkdocs serve` ([détails](docs/developpement/documentation.md)).

## Limites connues

- Les « heures au-delà de la durée standard » du pointage sont indicatives et n'alimentent pas la paie. Il n'y a pas de planning de postes, de pause ni de jour férié par site.
- Les rapports sont exportés en CSV uniquement. La masse salariale est ventilée par département actuel.
- Seules l'API HTTP générique et l'import CSV sont fournis pour les badgeuses ; les protocoles propriétaires ne sont pas gérés.
- Les écrans larges (tableaux de paie) défilent horizontalement sur mobile.
- La limitation de débit de l'authentification est en mémoire et par instance, et suppose que le proxy transmette `X-Forwarded-For`.
- Pas de spécification OpenAPI générée : la référence de l'API est rédigée à la main.

## Contribuer

Voir [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Licence

Le `Cargo.toml` du backend déclare `license = "Proprietary"`. Le dépôt ne contient pas de fichier `LICENSE`.
