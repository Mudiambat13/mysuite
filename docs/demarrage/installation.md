# Installation

## Avec Docker Compose

Prérequis : Docker et Docker Compose.

```bash
git clone <url-du-depot> mysuite && cd mysuite
cp .env.example .env
# Éditer .env : changer tous les mots de passe, puis générer la clé du MFA
sed -i "s/^MFA_ENCRYPTION_KEY=.*/MFA_ENCRYPTION_KEY=$(openssl rand -hex 32)/" .env
docker compose up --build -d

# Administrateur de plateforme (mot de passe lu dans MYSUITE_ADMIN_PASSWORD)
docker compose exec api mysuite create-admin admin@exemple.test "Admin Plateforme"

# Facultatif, jamais en production : société de démonstration fictive
docker compose exec api mysuite seed-demo
```

L'interface répond sur <http://localhost:8081> (`HTTP_PORT`). Conservez la clé `MFA_ENCRYPTION_KEY` : sans elle, les secrets MFA déjà enregistrés sont perdus.

Pour un usage réel, passez en HTTPS avec `COOKIE_SECURE=true`. Voir [Déploiement](../operations/deployment.md).

## Services

| Service | Rôle | Port |
|---|---|---|
| `db` | PostgreSQL 16, volume `dbdata` | interne |
| `api` | API Rust ; applique les migrations au démarrage | 8080, interne |
| `web` | Caddy : fichiers statiques du frontend et relais de `/api` | `HTTP_PORT` (8081) et `HTTPS_PORT` (8443) |

Deux services sont facultatifs et activés par profil : `minio` (`--profile s3`, stockage objet) et `prometheus` (`--profile monitoring`).

## Commandes de l'exécutable `mysuite`

| Commande | Effet |
|---|---|
| `mysuite` | Démarre l'API (applique les migrations si `RUN_MIGRATIONS=true`) |
| `mysuite migrate` | Applique les migrations puis quitte |
| `mysuite create-admin <email> <nom>` | Crée l'administrateur de plateforme avec `MYSUITE_ADMIN_PASSWORD` (12 caractères au moins, lettres et chiffres). Si l'adresse existe déjà, le compte devient administrateur de plateforme et son mot de passe n'est pas modifié |
| `mysuite seed-demo` | Crée une société fictive avec comptes et données |
| `mysuite seed-bulk [N]` | Crée la société fictive « volume » avec N employés (800 par défaut, 5000 au plus) pour les essais de volume. Voir [Jeu de données volumineux](../developpement/environnement.md#jeu-de-donnees-volumineux) |
| `mysuite rotate-mfa-key` | Change la clé de chiffrement du MFA ([procédure](configuration.md#rotation-de-la-cle-mfa)) |
| `mysuite migrate-documents-to-s3 [--dry-run]` | Déplace les pièces stockées en base vers S3 ([procédure](../operations/deployment.md#stockage-des-pieces-s3-minio)) |

## Vérifier le démarrage

```bash
docker compose ps
docker compose logs api | tail
curl -s http://localhost:8081/health/ready
```

`/health` indique que le processus répond, `/health/ready` que la base est joignable. Caddy relaie `/health*` vers l'API. L'image de l'API ne contient ni `curl` ni `wget` : lancez la sonde depuis l'hôte, via le port publié.

## Sans Docker

Voir [Environnement de développement](../developpement/environnement.md).
