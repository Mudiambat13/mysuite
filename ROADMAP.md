# Feuille de route

Ce qui n'est pas encore réalisé. Ce qui existe est décrit dans le `CHANGELOG.md` et dans les guides.

## À valider avant un usage réel

- Le modèle de règles pour la RDC : plafond CNSS, INPP, ONEM, abattements, ordre de la réduction et du plafond, assiette fiscale, paie en USD. Les valeurs viennent de sources secondaires.
- Le traitement fiscal des rappels d'exercices antérieurs et la base CNSS des rappels.
- Aucun taux n'est fourni pour les autres pays : à saisir et faire valider par un expert (voir `docs/business-rules/payroll.md`).

## Fonctionnel

- Performance : objectifs et évaluations.
- Formation : coûts et budgets, attestations jointes, rappels avant échéance.
- Recrutement : pièces jointes des candidats, courriels aux candidats, purge selon une durée de conservation.
- Notes de frais : justificatifs joints, indemnités kilométriques.
- Planning de postes et feuilles de temps ; jours fériés par site dans le calcul des congés.
- Workflows d'approbation configurables.
- Modèles de paiement prêts à l'emploi pour des banques et opérateurs précis ; connecteurs pour les protocoles propriétaires de badgeuses (seuls l'API HTTP générique et l'import CSV existent).
- Rapports avancés (XLSX, PDF).

## Sécurité

- WebAuthn (clés de sécurité). Les bibliothèques disponibles s'appuient sur OpenSSL, ce qui entre en conflit avec le choix de rustls.
- Chiffrement applicatif des pièces et analyse antivirus.
- Limitation de débit partagée entre instances (elle est aujourd'hui en mémoire, par instance).

## Exploitation et qualité

- Empreintes des images Docker (`tools/docker-digests.sh` existe, mais n'a pas pu être exécuté faute d'accès au registre), épinglage de MinIO, signature des images.
- Alertmanager derrière les règles Prometheus fournies.
- Test de restauration automatisé, tests de charge, test du stockage sur un vrai S3 ou MinIO.
- Tests E2E Playwright versionnés dans le dépôt et exécutés en CI (les scripts de `tools/` ne sont pas dans la CI).
- Spécification OpenAPI générée (utoipa) ; la référence de l'API est rédigée à la main.
