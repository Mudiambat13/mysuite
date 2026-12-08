# Avances et prêts

Écran : **Paie → Avances et prêts**. Les retenues se font sur la paie, sans intérêt.

## Saisie

Employé, type (avance ou prêt), libellé, montant total, **montant de l'échéance mensuelle** et premier mois de retenue. Le nombre d'échéances est déduit (au plus 120) et la dernière reçoit le solde. Exemple : 500 par échéances de 200 → 200, 200, 100. Montants à 2 décimales au plus. L'échéancier est immuable : pour le changer, annuler et recréer.

## Circuit

1. Saisie (`payroll_manage`), refusée si la paie du premier mois est déjà validée ou clôturée.
2. Approbation par **une autre personne** que le créateur.
3. Chaque échéance approuvée du mois est retenue sur la paie (ligne `LOAN_<identifiant>`, après cotisations et impôt).
4. À la validation de la paie, les échéances incluses passent à « appliquée » ; une échéance du mois non incluse (demande en attente ou approuvée après le calcul) bloque la validation : approuver ou annuler, puis recalculer.
5. L'annulation (motif obligatoire) annule les échéances restantes ; celles déjà retenues restent dans l'historique. Rien n'est supprimé ; `loan.create`, `loan.approve`, `loan.cancel` sont audités.

## Limite de retenue

Aucune limite n'est supposée. Le jeu de règles peut définir `loans.max_share_of_net` (ex. `"0.3"` = 30 % du net avant retenues, c'est-à-dire brut − cotisations salariales − impôt, **exemple de forme et non règle**). Si la somme des retenues `LOAN_*` du mois dépasse cette part, le calcul est refusé pour l'employé concerné.

## Non géré

Intérêts, remboursement anticipé partiel, retenue sur solde de tout compte.
