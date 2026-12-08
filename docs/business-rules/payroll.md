# Règles de paie

Ce document décrit ce que fait le moteur (`crates/payroll`). Les valeurs légales (taux, barèmes, plafonds) ne sont jamais dans le code : elles viennent du jeu de règles, voir la [référence du moteur](../reference/moteur-de-paie.md).

## Ordre de calcul

1. Salaire de base + indemnités = brut.
2. Cotisations salariales (taux × base, avec plafond optionnel) et cotisations employeur.
3. Assiette fiscale : le brut, ou le brut moins les cotisations salariales selon le paramètre du jeu de règles.
4. Impôt par barème progressif, par tranches.
5. Retenues.
6. Net = brut − cotisations salariales − impôt − retenues. Coût employeur = brut + charges patronales.

## Cycle d'une paie

Une paie est d'abord un brouillon recalculable, puis validée, puis clôturée (figée). Il n'y a qu'une paie non clôturée par période. Une simulation ne peut pas être validée.

Les données d'entrée sont figées dans `payroll_items.input`, le résultat détaillé dans `result`. La version des règles utilisée est `payroll_runs.rule_set_id` ; elle est fixée à la création de la paie, y compris pour `/recalculate`.

## Impôt : mécanismes optionnels

Aucune valeur légale n'est fournie, tout est paramétré par le jeu de règles. Dans l'ordre : impôt progressif, réduction pour personnes à charge, plafond de l'impôt, arrondi.

- **Réduction pour personnes à charge** : un taux par personne, un maximum, appliquée à l'impôt de la fraction d'assiette inférieure ou égale à une borne. Les personnes à charge ont un historique daté par employé (`employee_dependents`) ; 0 si absent.
- **Plafond de l'impôt** : une fraction de l'assiette.
- **Arrondi final** : à un multiple donné.

Chaque ajustement est expliqué sur la ligne d'impôt du bulletin.

## Plancher SMIG de la base CNSS

Si une cotisation porte `floor_to_minimum_wage`, sa base est au moins égale au minimum mensuel de la classe de l'employé (grille en vigueur, même devise que la société). Sans classe, sans grille ou si les devises diffèrent, aucun plancher n'est appliqué. Le contrôle de conformité des salaires est informatif et ne bloque jamais la paie.

## Pack RDC (`CD`)

Un modèle brouillon sourcé est proposé (voir [Pack paie RDC](../guide/paie-rdc.md)). Il n'est jamais approuvé automatiquement et ses valeurs, issues de sources secondaires, doivent être confirmées. Pour tout autre pays, aucun taux n'est fourni : un expert saisit les cotisations, l'impôt, les plafonds, les exonérations et les règles de change, avec source officielle et date de vérification, puis un second utilisateur approuve le jeu de règles.

## Avances et prêts

L'échéancier est fixé à la saisie : montant total, échéance mensuelle choisie, dernière échéance égale au solde, sans intérêt. Il est approuvé par une autre personne que le créateur.

Chaque échéance approuvée du mois devient une retenue `LOAN_<id>`, appliquée après impôt et cotisations. La validation de la paie applique les échéances incluses et refuse si une échéance du mois n'a pas été incluse. L'annulation (avec motif) concerne les échéances restantes et conserve l'historique.

La limite de retenue est le paramètre `loans.max_share_of_net` (part du net avant retenues). Il n'y a aucune limite par défaut. Les intérêts et le remboursement anticipé partiel ne sont pas gérés.

## Heures supplémentaires

Tout est dans le paramètre `overtime` du jeu de règles : `tiers` (code, libellé, coefficient), `monthly_hours_divisor`, `max_hours_per_month`, `excluded_from_contributions`, `excluded_from_tax`. Il n'y a aucune valeur par défaut, et sans paramétrage le calcul refuse les heures saisies.

Le taux horaire est le salaire de base mensuel complet divisé par le diviseur. La ligne `HS_<code>` vaut heures × taux × coefficient. La saisie se fait par employé, mois et palier ; une autre personne l'approuve ; elle est appliquée à la validation de la paie. Un mois validé n'accepte plus de saisie.

## Prorata des mois incomplets

`proration.mode` vaut `none` (défaut du moteur : mois payé en entier), `calendar_days` (jours présents / jours du mois) ou `fixed_days` (jours présents / `fixed_days`, plafonné à 1).

Le prorata s'applique au salaire de base, aux indemnités récurrentes (si `prorate_allowances`) et au plancher SMIG. Les déductions et les rappels ne sont pas proratisés. Les jours de présence se calculent à partir de la date d'entrée et de la date de sortie.

## Conversion de devise

`fx.rates[DEVISE]` donne le nombre d'unités de la devise de paie pour une unité de la devise d'origine. Seul le salaire de base est converti, avec l'arrondi du jeu de règles. Si le taux manque, le calcul est refusé. La conversion est tracée dans l'entrée du bulletin.

## Rappels de salaire

Voir [Rappels de salaire et régularisations](../guide/rappels-de-salaire.md).
