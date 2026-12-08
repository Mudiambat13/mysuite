#!/usr/bin/env bash
# Affiche la ligne `FROM image@sha256:…` à reporter dans les Dockerfile / docker-compose.yml pour épingler les images
# de base par empreinte (nécessite l'accès au registre ; Dependabot « docker » tient ensuite les empreintes à jour).
# Usage : tools/docker-digests.sh rust:1-bookworm debian:bookworm-slim node:22-alpine caddy:2-alpine postgres:16-alpine
set -euo pipefail
for img in "$@"; do
  digest=$(docker buildx imagetools inspect "$img" --format '{{json .Manifest.Digest}}' | tr -d '"')
  echo "${img%%:*}:${img#*:}@${digest}"
done
