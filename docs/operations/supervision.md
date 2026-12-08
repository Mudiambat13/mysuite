# Supervision (Prometheus)

L'API expose `GET /metrics` au format texte Prometheus (sans dépendance ajoutée).

## Ce qui est exposé

| Métrique | Contenu |
|---|---|
| `mysuite_http_requests_total{method,route,status}` | Requêtes par **modèle de route** (`/api/v1/employees/{id}`), verbe et statut |
| `mysuite_http_request_duration_seconds` | Histogramme des durées par route |
| `mysuite_http_in_flight` | Requêtes en cours |
| `mysuite_db_pool_connections{state="open\|idle"}` | Pool PostgreSQL |
| `mysuite_auth_rate_limited_total` | Refus de la limitation de débit d'authentification |
| `mysuite_build_info{version}`, `mysuite_uptime_seconds` | Version et durée de fonctionnement |

Aucune donnée personnelle, aucun identifiant de société ni d'employé, aucune URL réelle : seulement des compteurs techniques (les modèles de route évitent aussi une cardinalité non bornée).

## Protection

- `/metrics` **n'est pas relayé par le proxy web** (Caddy ne transmet que `/api/*` et `/health*`) : il n'est joignable que depuis le réseau des conteneurs.
- Défense en profondeur : définir `METRICS_TOKEN` dans `.env` exige `Authorization: Bearer <jeton>` (comparaison par empreinte). Mettre alors le jeton dans `deploy/prometheus/metrics_token` et décommenter `authorization` dans `prometheus.yml`.
- Ne jamais publier `/metrics` sur Internet.

## Démarrer Prometheus

```bash
docker compose --profile monitoring up -d        # ou : sudo podman compose --profile monitoring up -d
```

Interface sur `http://127.0.0.1:9090` (liée à la machine seulement ; depuis un autre poste, tunnel SSH : `ssh -L 9090:127.0.0.1:9090 serveur`). Rétention 30 jours. Les règles d'alerte de `deploy/prometheus/alerts.yml` couvrent : API injoignable, plus de 5 % de 5xx, 95e centile > 2 s, rafale de refus de limitation de débit, pool de connexions saturé. Pour recevoir les alertes (courriel, Telegram…), ajouter Alertmanager ou relier ces règles à Grafana ; ce n'est pas fourni ici.

Sous Fedora (SELinux), les montages de configuration portent le suffixe `:Z` ; les données Prometheus sont dans un volume nommé.

## Limites

Pas de métriques métier (nombre de paies, etc.) ni de traces distribuées. Les compteurs sont en mémoire : ils repartent de zéro au redémarrage de l'API (comportement normal pour Prometheus). Avec plusieurs instances de l'API, chaque instance est collectée séparément.
