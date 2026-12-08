# Architecture

MySuite est un monolithe modulaire : un seul binaire Rust, découpé en modules par domaine, qui parle à une base PostgreSQL. Le moteur de paie est isolé dans sa propre crate. Les choix sont expliqués dans les [décisions d'architecture](decisions/0001-monolithe-modulaire.md).

## Backend

Le workspace Cargo (`backend/`) contient trois crates.

| Crate | Responsabilité |
|---|---|
| `shared` | Rôles, matrice de permissions (`permissions.rs`), pagination. Aucune entrée/sortie. |
| `payroll` | Moteur de calcul pur : `compute(&PayrollInput, &RuleSet)` renvoie un résultat détaillé. Aucun accès à la base ni à l'horloge, donc déterministe. |
| `app` | API HTTP (Axum 0.8), accès PostgreSQL (SQLx 0.8), un module par domaine. |

Dans `crates/app/src`, les modules de domaine exposent une fonction `routes()` que `lib.rs` assemble sous `/api/v1` :

| Domaine | Modules |
|---|---|
| Accès | `auth/` (sessions, mots de passe, MFA, réinitialisation, limitation de débit), `tenants`, `notifications`, `notify` |
| Personnel | `organization`, `employees`, `contracts`, `contract_docs`, `documents`, `leave`, `recruitment`, `training` |
| Temps | `attendance`, `timeclock` (badgeuses et import) |
| Paie | `payroll`, `payroll_templates`, `wagegrid`, `backpay`, `overtime`, `loans`, `payments`, `payment_templates`, `pdf`, `expenses` |
| Pilotage | `reports`, `analytics`, `audit`, `metrics` |
| Infrastructure | `config`, `state`, `error`, `mail`, `blob` (stockage des pièces), `seed` |

`metrics` (`/metrics`) et les sondes `/health*` sont montées à la racine, hors de `/api/v1`.

Quelques conventions que le code applique partout :

- Le `tenant_id` vient de la session (extracteur `Auth`) et filtre chaque requête. Les tables métier ont des clés étrangères composites `(id, tenant_id)`.
- Les permissions se vérifient dans le handler avec `auth.require(Permission::…)`.
- Les requêtes SQL sont écrites avec `sqlx::query` et `.bind`, sans les macros `query!`.
- Les actions sensibles écrivent dans `audit_logs` dans la même transaction. La table est en ajout seul (triggers).
- Les notifications sont envoyées après le `commit` et ne font jamais échouer l'action métier.

## Frontend

React 19, Vite, TanStack Query pour le cache des données serveur, React Hook Form avec Zod pour les formulaires, Tailwind, Recharts pour les graphiques, i18next pour les textes. Chaque fonctionnalité est un dossier de `src/features`. Les routes sont déclarées dans `app/App.tsx` ; l'affichage d'un lien ou d'une page selon les permissions n'est qu'un confort, le serveur reste l'autorité.

## Flux en production

```text
navigateur ──▶ Caddy ──┬─ /api/*, /health*  ──▶ API (Axum) ──▶ PostgreSQL
                       └─ le reste ──▶ fichiers statiques du frontend
```

Le frontend et l'API partagent l'origine, ce qui permet un cookie `SameSite=Strict` sans configuration CORS. `/metrics` n'est pas relayé par Caddy.
