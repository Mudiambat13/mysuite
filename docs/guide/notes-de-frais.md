# Notes de frais

Écran : **Notes de frais**. Tout employé lié à un dossier peut soumettre ses frais ; l'approbation et le remboursement suivent un circuit à deux personnes.

## Catégories (RH, paie)

Chaque société définit ses catégories : code, libellé, **plafond par ligne** (facultatif) et **justificatif obligatoire** (facultatif). Aucune catégorie, aucun plafond ni règle n'est fourni par défaut ; une catégorie peut être désactivée sans perdre l'historique.

## Circuit

1. **Soumission** par l'employé : titre, devise (code ISO, aucune conversion), 1 à 50 lignes (date non future, catégorie, description, montant, n° de justificatif). Le plafond de la catégorie et le justificatif obligatoire sont contrôlés. La note n'est plus modifiable ensuite.
2. **Décision** par le responsable direct (équipe) ou les RH : approuver ou refuser (le refus doit être motivé). Nul ne décide sur sa propre note ; une note n'est décidée qu'une fois.
3. **Remboursement** par la paie (ou l'admin RH) : seule une note approuvée peut être marquée remboursée, avec une référence (virement, caisse…).
4. **Annulation** par l'employé tant que la note est en attente.

Visibilité : l'employé voit ses notes, le responsable celles de ses subordonnés directs, RH, paie et audit toutes les notes ; hors périmètre l'API répond 404. Les actions sont auditées (`expense.submit`, `expense.approve`, `expense.reject`, `expense.cancel`, `expense.pay`, `expense_category.*`). Les notes ne sont jamais supprimées.

## Non géré

Pièces jointes (seule la référence du justificatif est saisie), conversion de devises, barèmes kilométriques, avances sur frais, intégration automatique au paiement de la paie.
