# Rappels de salaire et régularisations

Écran : **Paie → Rappels de salaire** (lecture : `payroll_read`, saisie, approbation et annulation : `payroll_manage`).

![Rappels de salaire](../screenshots/47-rappels-de-salaire.png)

## Principes

1. **Par défaut, le rappel est payé et imposé dans le mois de sa date de paiement** : il est ajouté au brut de ce mois (ligne `RAPPEL`), donc dans l'assiette des cotisations et de l'impôt de ce mois. La note du bulletin rappelle la période d'origine, la date de paiement et le traitement appliqué.
2. **Période d'origine, date de paiement et montant sont obligatoires et immuables** : un déclencheur de base de données interdit toute modification des données d'un rappel et toute suppression. Seuls le statut (approbation, annulation, application) évolue.
3. **Approbation à deux** : le rappel doit être approuvé par une autre personne que son créateur (`403` sinon). Seuls les rappels approuvés et non appliqués, dont la date de paiement tombe dans le mois, entrent dans le calcul.
4. **Jamais de modification rétroactive d'un bulletin clôturé** : un rappel dont la période d'origine figure déjà dans une paie validée ou clôturée de l'employé est une **régularisation**. Un motif (5 à 500 caractères) est obligatoire, la paie d'origine est référencée (`regularization_of_run_id`) et le montant est payé dans une paie *ultérieure*. Si le mois de paiement est déjà validé ou clôturé, la saisie est refusée (`409`).
5. **Validation d'une paie** : elle est refusée tant qu'un rappel en attente ou approuvé de la période n'est pas inclus ; les rappels inclus passent à *appliqué* (avec la paie qui les a appliqués).
6. **Annulation** : motif obligatoire, impossible une fois le rappel appliqué.

## Exercice fiscal antérieur

Le jeu de règles contient un paramètre versionné et approuvé à deux, comme tous les autres :

```json
"back_pay": {
  "fiscal_year_start_month": 1,
  "prior_fiscal_year": { "mode": "block" }
}
```

- `fiscal_year_start_month` : premier mois de l'exercice (1 = janvier, **hypothèse par défaut à confirmer**).
- `prior_fiscal_year.mode` :
    - `block` (défaut) : le calcul est **refusé** pour tout rappel d'un exercice antérieur ; MySuite n'invente aucun traitement fiscal.
    - `current_month` : même traitement que les rappels courants.
    - `separate_rate` : impôt distinct au taux `rate`, hors barème progressif (ligne `TAX_RAPPEL_ANT`) ; `contributions_apply` (défaut vrai) indique si le rappel entre dans l'assiette des cotisations.
- Une période d'origine à cheval sur deux exercices est refusée : il faut la scinder en deux rappels.

!!! warning "À valider par un expert"
    Le traitement fiscal des rappels d'exercices antérieurs, la soumission du rappel aux cotisations CNSS et le début de l'exercice ne sont pas établis. Le mode `separate_rate` est un mécanisme paramétrable, **pas une règle légale** : n'activez un traitement qu'après validation, en le renseignant dans la source du jeu de règles.

## Audit

`back_pay.create`, `back_pay.approve`, `back_pay.cancel`, et la liste des rappels appliqués dans l'audit de validation de la paie.
