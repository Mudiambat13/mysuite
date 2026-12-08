# Heures supplémentaires

MySuite **ne suppose aucune règle** sur les heures supplémentaires : paliers, coefficients, diviseur horaire, plafond et traitement social/fiscal sont des paramètres du jeu de règles, versionnés et approuvés à deux. Le modèle RDC les laisse vides.

## Paramétrage (`overtime` dans le jeu de règles)

```json
"overtime": {
  "tiers": [{"code": "T1", "label": "Palier 1", "multiplier": "1.5"}],
  "monthly_hours_divisor": "173.33",
  "max_hours_per_month": "40",
  "excluded_from_contributions": false,
  "excluded_from_tax": false
}
```

Les valeurs ci-dessus sont **un exemple de forme**, pas une règle. À définir d'après le Code du travail et ses textes d'application, avec la source et la date de vérification à l'approbation.

- Taux horaire = salaire de base mensuel complet ÷ `monthly_hours_divisor`.
- Montant d'une ligne `HS_<code>` = heures × taux horaire × coefficient (arrondi du jeu de règles).
- `max_hours_per_month` (facultatif) : plafond par employé et par mois, tous paliers confondus.
- Les deux exclusions indiquent si les heures sortent de la base des cotisations et/ou de l'assiette de l'impôt.

## Circuit

Écran : **Paie → Heures supplémentaires** (`/payroll/overtime`) pour saisir, approuver et annuler.

1. Saisie (`payroll_manage`) : employé, mois, code de palier, nombre d'heures (> 0, 2 décimales), note. Refusée si la paie du mois est déjà validée ou clôturée.
2. Approbation par **une autre personne** que le créateur (principe des quatre yeux).
3. Au calcul de la paie, les saisies approuvées du mois sont ajoutées. Si le jeu de règles n'a pas de palier ou de diviseur, ou si le palier est inconnu ou le plafond dépassé, le calcul est refusé.
4. À la validation, les saisies incluses passent à « appliquée » ; une saisie du mois restée en attente ou approuvée après le calcul bloque la validation (approuver ou annuler, puis recalculer).
5. Annulation possible avec motif tant que la saisie n'est pas appliquée. Les données d'une saisie sont immuables et jamais supprimées ; l'ensemble est audité (`overtime.create`, `overtime.approve`, `overtime.cancel`).
