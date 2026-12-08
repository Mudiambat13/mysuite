#!/usr/bin/env bash
# Sauvegarde quotidienne de la base MySuite (pg_dump au format custom), avec rotation.
# Usage : deploy/fedora/backup.sh [dossier]   (défaut : /var/backups/mysuite)
# Le dossier doit être sur un autre disque ou être copié hors du serveur ; les sauvegardes contiennent des données
# salariales : droits 700 et chiffrement avant tout envoi à l'extérieur. Sauvegarder aussi .env (clés !) à part.
set -euo pipefail
cd "$(dirname "$0")/../.."
dest="${1:-/var/backups/mysuite}"
keep="${KEEP_DAYS:-14}"
set -a; . ./.env; set +a
umask 077
mkdir -p "$dest"
out="$dest/mysuite-$(date +%F-%H%M).dump"
podman compose exec -T db pg_dump -U "$POSTGRES_USER" -Fc "$POSTGRES_DB" > "$out.tmp"
# Contrôle : l'archive doit être lisible.
podman compose exec -T db pg_restore -l < "$out.tmp" > /dev/null
mv "$out.tmp" "$out"
find "$dest" -name 'mysuite-*.dump' -mtime +"$keep" -delete
echo "sauvegarde : $out ($(du -h "$out" | cut -f1))"
