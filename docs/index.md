# MySuite

MySuite est une application de gestion des ressources humaines pour plusieurs sociétés sur une même instance : dossiers du personnel, contrats, congés, pointage, paie, notes de frais, recrutement et formation. Le backend est écrit en Rust (Axum, SQLx, PostgreSQL), le frontend en React et TypeScript.

![Tableau de bord](screenshots/02-tableau-de-bord.png)

## Quatre règles de conception

- L'identifiant de société vient de la session, jamais de la requête. Une ressource d'une autre société répond 404.
- La paie est déterministe : un moteur de calcul pur, des règles versionnées, des données d'entrée figées, aucun taux légal dans le code.
- Les autorisations sont vérifiées par le serveur dans chaque handler ; l'interface se contente de masquer.
- Les actions sensibles sont écrites dans un journal d'audit en ajout seul, dans la même transaction que la modification.

## Par où commencer

| Vous êtes… | Lisez |
|---|---|
| Responsable de l'installation | [Installation](demarrage/installation.md), [Configuration](demarrage/configuration.md), [Déploiement](operations/deployment.md) |
| Administrateur RH | [Premiers pas](demarrage/premiers-pas.md), [Rôles et permissions](guide/roles.md), [Utilisateurs](guide/utilisateurs.md) |
| Responsable de paie | [Paie](guide/paie.md), [Règles de paie](business-rules/payroll.md) |
| Manager ou employé | [Congés](guide/conges.md), [Pointage](guide/pointage.md), [Sécurité du compte](guide/securite-compte.md) |
| Développeur | [Environnement](developpement/environnement.md), [Architecture](architecture/overview.md), [Contribuer](developpement/contribuer.md) |
| Audit et sécurité | [Modèle de sécurité](security/security-model.md), [Journal d'audit](guide/audit.md) |

## Modules

| Module | Contenu | Guide |
|---|---|---|
| Organisation | Sites, départements, postes | [Organisation](guide/organisation.md) |
| Employés | Dossiers, rémunération, indemnités, pièces | [Employés](guide/employes.md), [Documents](guide/documents.md) |
| Contrats | Contrats, avenants, résiliation, alertes, modèles PDF | [Contrats](guide/contrats.md), [Modèles](guide/modeles-contrat.md) |
| Congés | Types, soldes, demandes, approbation | [Congés](guide/conges.md) |
| Pointage | Entrée et sortie, corrections, badgeuses | [Pointage](guide/pointage.md), [Badgeuses](guide/badgeuses.md) |
| Paie | Jeux de règles, périodes, calcul, bulletins | [Paie](guide/paie.md), [Pack RDC](guide/paie-rdc.md), [SMIG](guide/smig.md) |
| Éléments de paie | Heures supplémentaires, avances et prêts, rappels de salaire, modèles de paiement | [Heures supplémentaires](guide/heures-supplementaires.md), [Avances et prêts](guide/avances-et-prets.md), [Rappels](guide/rappels-de-salaire.md), [Paiements](guide/modeles-paiement.md) |
| Notes de frais | Soumission, approbation, remboursement | [Notes de frais](guide/notes-de-frais.md) |
| Recrutement | Postes, candidats, embauche | [Recrutement](guide/recrutement.md) |
| Formation | Catalogue, sessions, inscriptions, certifications | [Formation](guide/formation.md) |
| Notifications | Cloche, courriel facultatif | [Notifications](guide/notifications.md) |
| Rapports | Mouvements, absences, masse salariale | [Rapports](guide/rapports.md) |
| Sécurité du compte | MFA, codes de secours, réinitialisation | [Sécurité du compte](guide/securite-compte.md) |

!!! warning "Paie et règles légales"
    MySuite ne contient aucune règle légale ou fiscale approuvée. Le modèle RDC fourni est un brouillon issu de sources secondaires. Les règles doivent être saisies ou confirmées par un expert, avec source officielle et date de vérification, puis approuvées par une seconde personne. Ce qui n'existe pas encore figure dans la [feuille de route](roadmap.md).
