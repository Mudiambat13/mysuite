# Changelog

## 0.6.0

### Paie
- Heures supplémentaires (`0018_overtime.sql`) : saisie par employé, mois et palier, approbation par une autre personne, application à la validation de la paie, lignes `HS_<code>`. Paliers, coefficients, diviseur horaire et plafond mensuel viennent du paramètre `overtime` du jeu de règles. Aucune valeur par défaut, le modèle RDC reste vide.
- Avances et prêts (`0019_loans.sql`) : échéancier sans intérêt, approbation par une autre personne, retenues `LOAN_*`, limite de retenue `loans.max_share_of_net` (aucune par défaut), échéances immuables.
- Rappels de salaire et régularisations (`0015_back_pays.sql`) : ajoutés au brut du mois de paiement. Période d'origine, date de paiement et montant sont obligatoires et immuables. Une régularisation exige un motif et ne modifie jamais le bulletin d'origine. Le traitement des exercices antérieurs se règle dans `back_pay` (défaut `block`).
- Modèles d'import et d'export de paiement par établissement ou opérateur (`0016_payment_templates.sql`) : versionnés, immuables, import tout-ou-rien avec simulation, export CSV via `?template_id=`.
- Coordonnées de paiement par employé (`0014_payment_details.sql`, historisées, compte masqué) et export CSV des ordres de paiement d'une paie validée ou clôturée. Les employés sans coordonnées sont signalés et exclus.
- Prorata des mois incomplets (`proration` du jeu de règles, aucun prorata par défaut), avec plancher SMIG proratisé et présence tracée dans le bulletin.
- Conversion de devise du salaire de base (`fx.rates`), avec trace dans l'entrée du bulletin ; refus si le taux manque.
- Grille SMIG (`0010_wage_grid.sql`) : import CSV avec vérification à blanc, source officielle obligatoire, versionnée par date d'effet et par société. Classe SMIG par employé avec historique (`/employees/{id}/wage-class`). Rapport de conformité (`/reports/smig-compliance`, `.csv`) : les salaires sous le minimum sont signalés, jamais bloquants. Option `floor_to_minimum_wage` sur une cotisation : base CNSS au moins égale au SMIG de la classe (décret 18/041, art. 8), sans effet si classe ou grille manquent. Écran « Grille SMIG et conformité » et carte « Classe » sur la fiche employé.
- Modèle RDC : ONEM 0,5 % et INPP 2026 (un modèle par catégorie d'employeur) ajoutés, plancher activé sur les lignes CNSS. La variante ex-Katanga (4 %) est retirée : le taux n'était que transitoire jusqu'en 2019 selon le décret.

### Nouveaux modules
- Formation (`0024_training.sql`) : catalogue de cours (la validité d'une certification est une donnée de la société), sessions avec places, inscriptions (demande, décision par le responsable ou les RH, jamais par soi-même, refus motivé, résultat présent ou absent). La capacité est contrôlée sous verrou et l'échéance de validité est figée au résultat. Une liste des certifications à renouveler est disponible. Permissions `training_*`, écran Formation.
- Recrutement (`0021_recruitment.sql`) : postes (brouillon, ouvert, clos), candidats et candidatures dans un parcours d'étapes propre à chaque société, historique et évaluations en ajout seul, embauche qui crée la fiche employé, anonymisation irréversible des candidats. Accès réservé aux RH. Écran Recrutement.
- Notes de frais (`0020_expenses.sql`) : catégories définies par société (plafond par ligne et justificatif facultatifs, aucune valeur par défaut), soumission multi-lignes, approbation par le responsable direct ou les RH (jamais par soi-même, refus motivé), remboursement avec référence, lignes immuables. Permissions `expense_*`, écran Notes de frais.
- Notifications dans l'application (`0022_notifications.sql`) : cloche avec compteur et page dédiée. Demandes à décider, décisions, remboursements, éléments de paie à approuver. Contenu générique, sans montant ni motif, chacun ne voit que les siennes.
- Notifications par courriel (`0023_notification_preferences.sql`) : activées par chaque utilisateur (désactivées par défaut), seulement si le SMTP est configuré. Titre général et lien, envoi détaché de l'action métier.

### Comptes et sécurité
- MFA obligatoire par société (`0013_mfa_policy.sql`) : `GET/PUT /security/policy`. L'administrateur doit avoir son propre MFA. Les membres sans MFA reçoivent `403 mfa_enrollment_required` hors configuration du MFA et sont redirigés dans l'interface. Audit `tenant.mfa_policy`.
- Rotation de `MFA_ENCRYPTION_KEY` : `mysuite rotate-mfa-key`. Rechiffrement atomique, relecture avant validation, abandon sans modification en cas d'erreur.
- Envoi facultatif du lien de réinitialisation par courriel (SMTP, `lettre`). L'échec d'envoi n'empêche pas l'émission du lien manuel. Audit `user.password_reset_emailed`. Le mot de passe SMTP n'apparaît jamais dans les journaux.
- Limitation de débit par IP sur l'authentification, CSP stricte, HSTS et Permissions-Policy (voir `docs/security/audit-2026-11.md`). `lettre` 0.11.24 et `zod` 4.

### Documents
- Pièces des employés (`0012_employee_documents.sql`) : PDF, PNG ou JPEG jusqu'à 5 Mo, type vérifié sur le contenu, échéances, téléchargement et suppression audités. Permissions `documents_read` et `documents_manage`, réservées aux rôles RH.
- Stockage S3/MinIO en option (`STORAGE_BACKEND=s3`, migration `0017`) : accès par l'API uniquement, SHA-256 vérifié à la lecture, objet retiré à la suppression. Testé contre un faux S3 (moto). Dépendances ajoutées : `rusty-s3`, `reqwest` (rustls). `url` et `cookie` mis à jour (avis RustSec).
- `mysuite migrate-documents-to-s3 [--dry-run]` : contrôle SHA-256 avant bascule, reprenable, audité.
- Modèles de contrat par société (`0011_contract_templates.sql`) : texte fourni par la société, champs de fusion contrôlés, salaire jamais fusionné. Génération PDF d'un contrat, auditée.

### Exploitation
- `/metrics` au format Prometheus, sans dépendance ajoutée : requêtes par route, verbe et statut, durées, requêtes en cours, pool PostgreSQL, refus de limitation de débit, version, uptime. Jeton facultatif `METRICS_TOKEN`, profil compose `monitoring`, règles d'alerte.
- Guide d'hébergement Fedora Server (Podman, firewalld, SELinux, sauvegardes). Images qualifiées `docker.io/...`, `SITE_ADDRESS`, `HTTP_PORT` et `HTTPS_PORT` configurables, `restart: unless-stopped`, unités systemd et sauvegarde quotidienne dans `deploy/fedora/`.
- Chaîne d'approvisionnement : GitHub Actions épinglées par SHA, SBOM CycloneDX (Rust et npm) produit par la CI, script `tools/docker-digests.sh`. Node 22.12 ou plus (`engines`, `.nvmrc`), `vitest` 5, `npm audit` à 0, `ignore-scripts`, `engine-strict`, `cargo deny`, `--locked`, Dependabot, jeton CI en lecture seule.

### Données de test et dépendances
- `mysuite seed-bulk [N]` : société fictive « volume » de 1 à 5000 employés (800 par défaut) avec hiérarchie, contrats, rémunérations, congés, pointages, jeu de règles de paie démo et formations. Déterministe, insertions groupées, test d'intégration.
- `serde_json` 1.0.157, `serde` 1.0.230 et `pin-project-lite` 0.2.19 : correctifs des avis RUSTSEC-2026-0649 et RUSTSEC-2026-0650 et retrait de versions yankées (`Cargo.lock` seul).

### Interface
- Page de présentation publique sur `/` avant la connexion. La déconnexion y ramène et le cache de session est vidé. Une session expirée renvoie directement à la page de connexion.

## 0.5.0
- Pack paie RDC : modèle de jeu de règles **brouillon** (CDF, mensuel) avec provenance par paramètre, niveau de confiance, points à compléter et sources liées ; jamais approuvé automatiquement ; avertissement si la devise de la société diffère. Valeurs issues de sources secondaires, à faire confirmer par un expert (IPR remplacé par l'IRPP au 01/01/2026 selon ces sources).
- Moteur de paie : réduction d'impôt pour personnes à charge, plafond de l'impôt en % de l'assiette, arrondi à un multiple, explication de chaque ajustement sur le bulletin (écran et PDF). Comportement inchangé pour les jeux de règles existants.
- Personnes à charge par employé avec historique daté (`/employees/{id}/dependents`, migration `0009_tax_dependents.sql`), accès comme la rémunération, audité.

## 0.4.0
- Documentation : site MkDocs Material (guides par rôle et module, règles métier, référence API/permissions/base/moteur de paie, sécurité, exploitation, développement), build strict, publication GitHub Pages via GitHub Actions (`.github/workflows/docs.yml`).
- Sécurité du compte : MFA TOTP (RFC 6238, SHA‑1, 6 chiffres, 30 s, tolérance ±1 pas, anti-rejeu), secret chiffré au repos (AES‑256‑GCM, clé `MFA_ENCRYPTION_KEY`), 10 codes de secours à usage unique stockés hachés, connexion en deux étapes (défi de 5 min, 5 essais, échecs comptés pour le verrouillage du compte), activation/désactivation/régénération soumises au mot de passe (et au code pour les deux dernières), réinitialisation du MFA par un administrateur (même société, jamais sur soi-même, sessions révoquées, audit).
- Réinitialisation de mot de passe émise par un administrateur (aucun SMTP : lien à usage unique, 1 h, haché, un seul lien valide par utilisateur ; l'utiliser ferme toutes les sessions et lève le verrouillage ; message d'erreur unique). Pages « Sécurité » (QR code généré localement), connexion en deux étapes, `/reset-password`, actions sur la page Utilisateurs. Migration `0008_account_security.sql`.
- **Changement d'API** : `POST /auth/login` peut répondre `{mfa_required, mfa_token}` au lieu du profil quand le MFA est actif.

## 0.3.0
- Badgeuses : API appareil (`POST /api/v1/device/punches`, clé `Bearer` hachée, révocable, idempotente), import CSV avec simulation, correspondance badge → employé (repli sur le matricule), journal brut des passages (inconnus/refusés conservés et retraitables). Migration `0007_timeclock.sql`.
- Pointage : entrée/sortie en libre-service (heure du serveur), corrections et saisies RH avec motif obligatoire et audit avant/après, impossibilité de corriger son propre pointage, résumé par employé (jours, heures, retards, heures au-delà de la durée standard indicatives) et export CSV audité ; paramètres par société (fuseau, heure de début, tolérance, durée standard). Migration `0006_attendance.sql`.
- Rapports : mouvements (entrées/sorties), absences approuvées (par type et département), masse salariale (paies clôturées non simulées uniquement, permission paie requise) ; filtres, graphiques, exports CSV audités (BOM UTF-8, neutralisation des formules).
- Graphiques interactifs (composant `components/charts.tsx`) : infobulles, légende cliquable pour masquer/afficher une série, bascule barres/courbe/aires, clic sur un point pour son détail ; tableau de bord avec anneau cliquable et changement de dimension (département, site, contrat, statut). Vérifié dans le navigateur par `tools/capture-charts.cjs`.
- Thème : sélecteur Clair / Système / Sombre (en-tête et page de connexion), « Système » suit le réglage de l'OS en direct, choix mémorisé par navigateur ; infobulles et axes des graphiques adaptés au sombre. Vérifié par `tools/capture-themes.cjs`.
- Interface mobile : menu en tiroir sous 768 px, en-tête compact, aucun débordement horizontal sur les pages vérifiées.

## 0.2.0
- Contrats : création (un seul contrat actif par employé, CDD avec date de fin), avenants (historique conservé, prolongation de la date de fin), résiliation, alertes d'échéance et de fin de période d'essai ; réservé RH et auditeur (lecture).
- Bulletins PDF : génération sans dépendance externe, mêmes contrôles d'accès que l'écran, téléchargement audité (`payslip.download`), mention SIMULATION si la paie n'est pas approuvée.
- Correctif : pagination par query string (`?page=&limit=`) sur employés et audit.

## 0.1.0 — socle initial
- Phase 0 : monorepo, Docker Compose, migrations PostgreSQL, configuration par variables d'environnement, logs JSON, health checks (`/health`, `/health/ready`), CI.
- Phase 1 (partielle) : multi-société, authentification par sessions, RBAC, audit append-only, layout React.
- Phase 2 (partielle) : organisation, dossiers employés, rémunération, export CSV.
- Phase 3 (partielle) : congés avec soldes et approbation manager.
- Phase 4 (partielle) : moteur de paie Decimal versionné, simulation/validation/clôture, bulletins consultables à l'écran.
