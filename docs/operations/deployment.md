# Déploiement

Pour un essai sur un serveur domestique Fedora (Podman, firewalld, SELinux), voir [Hébergement Fedora](fedora-maison.md).

## Mise en production

1. Sur un serveur Linux avec Docker, copier `.env.example` vers `.env` et remplacer tous les secrets. Mettre `COOKIE_SECURE=true`.
2. Servir l'application en HTTPS : le cookie `Secure` n'est pas renvoyé en HTTP. Le plus simple est de renseigner un nom de domaine dans `SITE_ADDRESS`, Caddy obtient alors le certificat tout seul (ports 80 et 443 à publier : `HTTP_PORT=80`, `HTTPS_PORT=443`). Avec un autre proxy TLS devant le service `web`, il doit transmettre `X-Forwarded-For`.
3. Lancer `docker compose up --build -d`, puis `docker compose exec api mysuite create-admin <email> "<nom>"`. Les migrations s'appliquent au démarrage (`RUN_MIGRATIONS=true`).
4. Mettre en place la surveillance : `/health/ready`, les journaux de l'API et les [métriques Prometheus](supervision.md), et les [sauvegardes](backup-restore.md).

PostgreSQL ne doit pas être exposé publiquement. `seed-demo` et `seed-bulk` ne se lancent jamais en production. La limitation de débit de l'authentification est intégrée à l'API (voir [Configuration](../demarrage/configuration.md)) ; elle repose sur `X-Forwarded-For`.

## Stockage des pièces (S3 / MinIO)

Par défaut, les pièces des employés sont stockées en base (sauvegardées avec elle). Pour les placer dans un stockage objet compatible S3 :

1. Créez un bucket **privé** (pas d'accès public) avec chiffrement au repos et, idéalement, versionnement.
2. Créez une clé d'accès limitée à ce bucket (lecture, écriture, suppression).
3. Dans `.env` : `STORAGE_BACKEND=s3`, `S3_ENDPOINT`, `S3_BUCKET`, `S3_REGION`, `S3_ACCESS_KEY`, `S3_SECRET_KEY` (`S3_PATH_STYLE=true` pour MinIO, `false` pour AWS S3). Un MinIO local est proposé par `docker compose --profile s3 up`.
4. Redémarrez l'API. Seules les **nouvelles** pièces vont dans le bucket ; les anciennes restent en base et restent lisibles.

Comportement et garanties :

- Les téléchargements passent par l'API : droits, isolation par société et audit s'appliquent ; aucune URL du bucket n'est donnée au navigateur.
- Les clés d'objet sont `{société}/{document}`, générées par le serveur.
- L'empreinte SHA-256 est conservée en base et vérifiée à chaque lecture : un objet altéré ou remplacé est refusé.
- À la suppression, l'objet est retiré du bucket ; en cas d'échec il reste orphelin et l'audit indique `object_removed: false`.
- **Sauvegardes** : le bucket doit être sauvegardé en plus de la base (réplication, versionnement). Une sauvegarde de la base seule ne contient plus les pièces stockées dans le bucket.
- **Migration des pièces existantes** (stockées en base) vers le bucket : `mysuite migrate-documents-to-s3 --dry-run` compte les pièces à migrer, puis `mysuite migrate-documents-to-s3` les migre. Pour chaque pièce : envoi, relecture avec contrôle SHA-256, puis seulement alors bascule en base (contenu vidé, clé d'objet enregistrée) ; l'opération est reprenable (une pièce déjà migrée est ignorée), journalisée (`document.migrate_storage`) et sort avec un code d'erreur si une pièce échoue. Sauvegarder la base avant ; faire d'abord un essai sur une copie.
