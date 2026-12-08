# Formation

Écran **Formation** : catalogue de cours, sessions planifiées, inscriptions avec validation et suivi des certifications. Rien n'est supposé : la validité d'une certification est une donnée que **votre société** saisit sur le cours.

## Qui peut quoi

| Action | Qui |
|---|---|
| Voir le catalogue et les sessions | tout compte ayant un accès formation |
| Demander sa propre inscription, annuler la sienne | employé, responsable, paie, RH |
| Décider une demande (approuver / refuser avec motif) | responsable direct (son équipe) ou RH ; jamais pour soi-même |
| Créer cours et sessions, inscrire un tiers, enregistrer présent/absent, annuler une session | RH |
| Voir toutes les inscriptions | RH, auditeur |

## Parcours

1. Les RH créent un **cours** (code, intitulé, organisme, durée, et `validité en mois` si le cours est certifiant) puis une **session** (dates, lieu, nombre de places).
2. Un employé demande l'inscription (ou les RH l'inscrivent) : état *En attente*. Le responsable et les RH reçoivent une [notification](notifications.md).
3. La décision approuve (dans la limite des places : *session complète* sinon) ou refuse (motif obligatoire). L'employé est notifié.
4. Après le début de la session, les RH enregistrent **Présent** ou **Absent**. Ce résultat est définitif.
5. Pour un *Présent* sur un cours certifiant, la date de validité est calculée une fois : **fin de session + validité du cours**. Modifier le cours ensuite ne réécrit pas l'historique.

## Suivi des échéances

Cocher *Certifications échues ou à échéance sous 90 jours* (API : `expiring_days`) liste les certifications à renouveler.

## Garde-fous

- Pas de suppression : une inscription passée fait partie de l'historique de formation (annulation, refus et résultats sont des états définitifs, protégés en base).
- Une session annulée annule ses inscriptions en attente ou approuvées ; elle ne peut plus l'être si des résultats sont enregistrés.
- Tout est cloisonné par société et audité (`training.*`).

## Limites

Pas encore de coût de formation, de budget, de pièces jointes (attestations), de rappel automatique avant échéance ni de lien avec la paie.
