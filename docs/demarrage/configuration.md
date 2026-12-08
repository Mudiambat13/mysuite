# Configuration

L'API se configure uniquement par variables d'environnement. Avec Docker Compose, elles viennent du fichier `.env` (modèle : `.env.example`).

## Variables de l'API

| Variable | Défaut | Description |
|---|---|---|
| `DATABASE_URL` | obligatoire | URL de connexion PostgreSQL |
| `BIND_ADDR` | `0.0.0.0:8080` | Adresse d'écoute |
| `COOKIE_SECURE` | `true` (`false` dans `.env.example`) | Attribut `Secure` du cookie de session. À mettre à `false` uniquement en HTTP local |
| `SESSION_TTL_HOURS` | `12` | Durée de vie d'une session |
| `RUN_MIGRATIONS` | `true` | Applique les migrations au démarrage |
| `PAYROLL_FOUR_EYES` | `true` | Interdit au créateur d'un jeu de règles de paie de l'approuver |
| `CORS_ORIGIN` | vide | Origine CORS autorisée. À laisser vide quand le frontend et l'API partagent l'origine |
| `AUTH_RATE_LIMIT_PER_MINUTE` | `20` | Requêtes par minute et par IP sur `/auth/login`, `/auth/login/mfa` et `/auth/reset-password`. `0` désactive la limite |
| `MFA_ENCRYPTION_KEY` | vide | 32 octets en hexadécimal (`openssl rand -hex 32`). Sans elle, le MFA est indisponible |
| `METRICS_TOKEN` | vide | Si défini, `/metrics` exige ce jeton (voir [Supervision](../operations/supervision.md)) |
| `RUST_LOG` | `info,sqlx=warn` | Filtre des journaux (format JSON) |

### Courriel

Facultatif. Sans `SMTP_HOST`, aucun courriel n'est envoyé et le lien de réinitialisation de mot de passe se transmet à la main. Les courriels servent à ce lien et aux notifications des utilisateurs qui les ont activées.

| Variable | Description |
|---|---|
| `SMTP_HOST`, `SMTP_PORT` | Serveur SMTP. Le port par défaut est 587 (STARTTLS), ou 465 avec `SMTP_TLS=implicit` |
| `SMTP_TLS` | `implicit` pour le TLS implicite, toute autre valeur ou rien pour STARTTLS |
| `SMTP_USERNAME`, `SMTP_PASSWORD` | Identifiants, envoyés seulement si les deux sont définis |
| `SMTP_FROM` | Adresse d'expédition. Obligatoire si `SMTP_HOST` est défini |
| `APP_BASE_URL` | Adresse publique de l'application, utilisée dans les liens (par exemple `https://rh.exemple.cd`). Obligatoire si `SMTP_HOST` est défini |

### Stockage des pièces

| Variable | Défaut | Description |
|---|---|---|
| `STORAGE_BACKEND` | `db` | `db` (en base) ou `s3` |
| `S3_ENDPOINT`, `S3_BUCKET` | | Obligatoires avec `s3` |
| `S3_ACCESS_KEY`, `S3_SECRET_KEY` | | Obligatoires avec `s3` |
| `S3_REGION` | `us-east-1` | |
| `S3_PATH_STYLE` | `true` | `false`, `0` ou `no` pour les URL de type bucket.hôte (AWS S3) |

La mise en place est décrite dans [Déploiement](../operations/deployment.md#stockage-des-pieces-s3-minio).

### Commandes d'administration

| Variable | Utilisée par |
|---|---|
| `MYSUITE_ADMIN_PASSWORD` | `mysuite create-admin` |
| `MFA_ENCRYPTION_KEY_NEW` | `mysuite rotate-mfa-key` |

## Variables de Docker Compose

Ces variables sont lues par `docker-compose.yml`, pas par l'API.

| Variable | Défaut | Description |
|---|---|---|
| `POSTGRES_USER`, `POSTGRES_PASSWORD`, `POSTGRES_DB` | | Initialisation de PostgreSQL ; doivent correspondre à `DATABASE_URL` |
| `HTTP_PORT` | `8081` | Port HTTP publié sur l'hôte |
| `HTTPS_PORT` | `8443` | Port HTTPS publié sur l'hôte |
| `SITE_ADDRESS` | `:80` | Adresse servie par Caddy. Un nom de domaine active le HTTPS automatique ; il faut alors `COOKIE_SECURE=true` |

!!! warning "Clé MFA"
    Perdre `MFA_ENCRYPTION_KEY` rend les secrets MFA existants inutilisables. Un administrateur doit alors [réinitialiser le MFA](../guide/utilisateurs.md#reinitialiser-le-mfa) des comptes concernés. Sauvegardez la clé séparément de la base.

## Paramètres par société

Ces réglages se font dans l'application, pas par variables d'environnement.

| Paramètre | Où | Contenu |
|---|---|---|
| Pointage | Pointage, Paramètres | Fuseau IANA, heure de début, tolérance de retard, durée standard |
| Types de congé | Congés | Droits annuels, avec ou sans solde |
| Règles de paie | Paie | Jeux de règles versionnés et approuvés |
| MFA obligatoire | Sécurité | Voir [Sécurité du compte](../guide/securite-compte.md) |

## Reverse proxy

Le service `web` (Caddy) relaie `/api` vers l'API et transmet `X-Forwarded-For`. La limitation de débit et le journal des connexions lisent cet en-tête : si l'API est exposée sans ce proxy, un client peut le falsifier. Le HTTPS est obligatoire en production. La limitation est tenue en mémoire par instance.

## Rotation de la clé MFA

Pour changer `MFA_ENCRYPTION_KEY` sans réinitialiser le MFA des comptes :

1. Sauvegarder la base et l'ancienne clé.
2. Arrêter l'API (la table `user_mfa` est verrouillée en écriture pendant l'opération).
3. Générer la nouvelle clé : `openssl rand -hex 32`.
4. Lancer, avec l'ancienne clé dans `MFA_ENCRYPTION_KEY` et la nouvelle dans `MFA_ENCRYPTION_KEY_NEW` :
   `mysuite rotate-mfa-key` (ou `docker compose run --rm -e MFA_ENCRYPTION_KEY_NEW=… api mysuite rotate-mfa-key`).
5. Le nombre de secrets rechiffrés est affiché. Remplacer `MFA_ENCRYPTION_KEY` par la nouvelle clé, puis redémarrer l'API.

L'opération est atomique : un secret illisible avec l'ancienne clé, ou une relecture impossible avec la nouvelle, abandonne tout sans rien modifier. Les codes de secours et les sessions ne sont pas touchés. Conserver l'ancienne clé jusqu'à vérification d'une connexion avec MFA.
