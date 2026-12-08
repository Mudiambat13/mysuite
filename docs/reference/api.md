# Référence de l'API

Base : `/api/v1`. Authentification : cookie de session `mysuite_session` (`HttpOnly`, `SameSite=Strict`) sauf API appareil (`Bearer`).

## Conventions

| Sujet | Règle |
|---|---|
| CSRF | Toute requête modifiante exige `X-Requested-With: mysuite` |
| Erreurs | `{ "code", "message", "correlation_id" }` |
| Pagination | `?page=&limit=` (max 100) |
| Dates | RFC 3339 ; montants en chaînes décimales |
| Codes | 401 non authentifié · 403 permission · 404 hors périmètre/inexistant · 409 conflit d'état · 422 validation · 429 verrouillage · 503 indisponible |

## Routes par domaine

| Domaine | Routes |
|---|---|
| Hors `/api/v1` | `GET /health`, `GET /health/ready` (sondes), `GET /metrics` (Prometheus, jeton facultatif, non relayé par Caddy) |
| Authentification | `POST /auth/login`, `/auth/login/mfa`, `/auth/logout`, `/auth/switch-tenant`, `/auth/change-password`, `/auth/reset-password` ; `GET /auth/me`, `/auth/sessions` ; `DELETE /auth/sessions/{id}` |
| MFA | `GET /auth/mfa` ; `POST /auth/mfa/setup`, `/enable`, `/disable`, `/recovery-codes` |
| Plateforme | `GET/POST /platform/tenants` |
| Utilisateurs | `GET/POST /users` ; `PUT /users/{id}/role` ; `POST /users/{id}/mfa-reset`, `/password-reset` |
| Organisation | `/org/sites`, `/org/departments`, `/org/positions` (GET/POST) |
| Formation | `GET/POST /training/courses`, `POST /training/courses/{id}/active`, `GET/POST /training/sessions`, `POST /training/sessions/{id}/cancel`, `GET/POST /training/enrollments` (`scope=mine\|team\|all`, `status`, `expiring_days`), `POST /training/enrollments/{id}/decide\|outcome\|cancel` |
| Préférences de notification | `GET/PUT /notifications/preferences` (courriel, désactivé par défaut) |
| Notifications | `GET /notifications?unread=true`, `GET /notifications/count`, `POST /notifications/{id}/read`, `POST /notifications/read-all` (chacun ne voit que les siennes) |
| Recrutement | `GET/POST /recruitment/stages`, `POST /recruitment/stages/{id}` ; `GET/POST /recruitment/openings`, `POST /recruitment/openings/{id}/status` ; `GET/POST /recruitment/openings/{id}/applications` ; `GET /recruitment/applications/{id}`, `POST …/move`, `POST …/evaluations`, `POST …/hire` ; `POST /recruitment/candidates/{id}/anonymize` (`recruitment_read` / `recruitment_manage`, RH seulement) |
| Notes de frais | `GET/POST /expenses/categories`, `POST /expenses/categories/{id}/active` (`expense_categories_manage`) ; `GET /expenses/claims?scope=mine\|team\|all&status=`, `GET /expenses/claims/{id}`, `POST /expenses/claims` (`expense_own`), `POST /expenses/claims/{id}/decision` (`expense_approve`), `POST /expenses/claims/{id}/cancel` (auteur), `POST /expenses/claims/{id}/pay` (`expense_pay`) |
| Avances et prêts | `GET /payroll/loans?status=&employee_id=` et `GET /payroll/loans/{id}/installments` (`payroll_read`), `POST /employees/{id}/loans`, `POST /payroll/loans/{id}/approve` (autre personne que le créateur), `POST /payroll/loans/{id}/cancel` (`payroll_manage`, motif) |
| Heures supplémentaires | `GET /payroll/overtime?year=&month=&status=&employee_id=` (`payroll_read`), `POST /employees/{id}/overtime`, `POST /payroll/overtime/{id}/approve` (autre personne que le créateur), `POST /payroll/overtime/{id}/cancel` (`payroll_manage`, motif) |
| Rappels de salaire | `GET /payroll/back-pays?status=&employee_id=` (`payroll_read`), `POST /employees/{id}/back-pays`, `POST /payroll/back-pays/{id}/approve` (autre personne que le créateur), `POST /payroll/back-pays/{id}/cancel` (`payroll_manage`) |
| Modèles de paiement | `GET/POST /payment-templates` (`compensation_read` / `compensation_manage`), `POST /payment-templates/{id}/archive`, `POST /payment-details/import` (`dry_run` possible), `GET /payroll/runs/{id}/payments.csv?template_id=` |
| Paiements | `GET/POST /employees/{id}/payment-details` (`compensation_read` / `compensation_manage`, compte masqué), `GET /payroll/runs/{id}/payments` et `.csv` (`payroll_manage`, paie validée ou clôturée hors simulation) |
| Politique MFA | `GET/PUT /security/policy` (`users_manage`) ; les sessions sans MFA reçoivent `403 mfa_enrollment_required` sauf sur `/auth/*` |
| Pièces | `GET/POST /employees/{id}/documents` (POST : corps = octets du fichier, `?name&kind&expires_on`), `GET /documents/{id}/download`, `DELETE /documents/{id}`, `GET /documents/expiring?days=` (`documents_read` / `documents_manage`) |
| Modèles de contrat | `GET/POST /contract-templates` (POST : `contracts_manage`), `GET /contract-templates/{id}`, `GET /contracts/{id}/document.pdf?template_id=` (`contracts_read`) |
| Grille SMIG | `GET/POST /wage-grids` (POST : `payroll_rules_manage`, `dry_run` possible), `GET /wage-grids/{id}`, `GET/POST /employees/{id}/wage-class`, `GET /reports/smig-compliance[.csv]` (`compensation_read`) |
| Employés | `GET/POST /employees` ; `GET /employees/me`, `/employees/export.csv` ; `GET/PUT /employees/{id}` ; `/{id}/compensation`, `/{id}/dependents` (GET `compensation_read` / POST `compensation_manage`), `/{id}/pay-items` |
| Contrats | `GET/POST /contracts` ; `GET /contracts/expiring` ; `POST /contracts/{id}/terminate`, `/amendments` |
| Congés | `/leave/types`, `/leave/balances`, `/leave/balances/me`, `/leave/requests`, `/leave/requests/{id}/decision`, `/leave/requests/{id}/cancel` |
| Paie | `/payroll/rule-sets`, `/payroll/rule-sets/{id}/approve`, `/payroll/periods`, `/payroll/runs`, `/payroll/runs/{id}`, `/recalculate`, `/validate`, `/close` |
| Règles (modèles) | `GET /payroll/rule-set-templates` (`payroll_rules_manage`) : modèles brouillons avec provenance, points à compléter et sources |
| Bulletins | `GET /payslips/me`, `/payslips/{item_id}`, `/payslips/{item_id}/pdf` |
| Pointage | `/attendance/settings`, `/clock-in`, `/clock-out`, `/me`, `/entries`, `/entries/{id}`, `/summary`, `/summary.csv` |
| Badgeuses | `/attendance/devices`, `/devices/{id}/revoke`, `/badges`, `/badges/{id}`, `/import`, `/punches`, `/punches/reprocess` ; `POST /device/punches` |
| Rapports | `/reports/headcount`, `/movements`, `/absences`, `/payroll-cost` (+ `.csv`), `/dashboard`, `/audit` |

Les corps de requête de l'authentification, du pointage et des badgeuses sont détaillés dans [API : détails des requêtes](../api/openapi.md).

!!! info "OpenAPI"
    Il n'y a pas de spécification OpenAPI générée ; cette page est rédigée à la main. Voir la [feuille de route](../roadmap.md).
