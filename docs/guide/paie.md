# Paie

![Paie](../screenshots/08-paie.png)

## Cycle de vie

```text
Jeu de règles (brouillon) ──approbation par une 2e personne──▶ approuvé
        │
        ▼
Période ──▶ Exécution (brouillon) ◀──recalcul──┐
                  │                            │
                  └──────────valider──▶ validée ──clôturer──▶ clôturée (figée)
```

1. **Jeu de règles** (responsable paie) : arrondi, cotisations salariales et patronales (taux, base, plafond), barème de l'impôt, assiette. Obligatoires pour approuver : **source officielle** et **date de vérification**. Un jeu de démonstration ne peut pas être approuvé.
2. **Approbation** : par une autre personne que le créateur (`PAYROLL_FOUR_EYES=true`).
3. **Période** puis **Préparer une paie** : une seule paie non clôturée par période. Option **simulation** : calcul sans effet, jamais validable.
4. **Recalcul** tant que la paie est en brouillon.
5. **Validation** puis **clôture** : les lignes sont figées.

## Détail du calcul

![Détail du calcul](../screenshots/09-paie-detail-calcul.png)

Pour chaque employé : brut, cotisations, assiette fiscale, impôt par tranches, retenues, net et coût employeur, avec le détail ligne par ligne. Les données d'entrée sont figées avec la ligne (`payroll_items.input`).

## Bulletins

Un bulletin PDF est généré sans dépendance externe, avec les mêmes contrôles d'accès que l'écran ; le téléchargement est audité (`payslip.download`). La mention **SIMULATION** apparaît si la paie n'est pas approuvée. Les employés voient leurs bulletins dans **Mes bulletins** (paies clôturées uniquement).

## Ce qui n'est pas géré

Conversion des primes et retenues en devise, intérêts sur prêts. Voir [règles de paie](../business-rules/payroll.md) et [feuille de route](../roadmap.md).

## Ordres de paiement

Une paie **validée ou clôturée** (jamais une simulation) affiche la carte *Ordres de paiement* (permission `payroll_manage`).

![Ordres de paiement](../screenshots/46-ordres-de-paiement.png)

- **Coordonnées** : fiche employé → *Rémunération* → *Coordonnées de paiement* (`compensation_manage`). Mode : virement bancaire, mobile money ou espèces ; banque ou opérateur, compte ou numéro, titulaire facultatif ; **datées** (la ligne en vigueur à la fin de la période est utilisée). Le compte n'est jamais affiché en clair (quatre derniers caractères seulement) et n'apparaît pas dans l'audit.
- **Export CSV** : un ordre par employé dont le net est positif, avec référence `PAIE-AAAA-MM-matricule`. Les employés **sans coordonnées sont exclus du CSV** et listés dans l'écran. Le « + » initial d'un numéro est retiré dans le CSV (Excel le lirait comme une formule) ; ouvrez le fichier en important la colonne Compte en texte pour conserver les zéros initiaux.
- **Format** : CSV générique par défaut, ou **modèle d'export** personnalisé par banque ou opérateur (voir [Modèles de paiement](modeles-paiement.md)). Aucun format bancaire propriétaire n'est imposé.
- **Rappels de salaire** : voir [Rappels de salaire](rappels-de-salaire.md).
- **Audit** : `employee.payment_details`, `payroll.payments_export` (nombre d'ordres et total).
