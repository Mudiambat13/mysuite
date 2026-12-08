# Recrutement

Écran : **Recrutement** (admin RH et gestionnaire RH uniquement : ce sont des données personnelles de candidats ; managers, paie et audit n'y accèdent pas).

## Parcours

1. **Poste** : intitulé, description, nombre de postes. Brouillon → **ouvert** → clos ou annulé. Les candidatures ne s'ajoutent que sur un poste ouvert.
2. **Candidature** : prénom, nom, courriel, téléphone, source. Un candidat déjà connu (même courriel) est réutilisé ; il ne peut postuler qu'une fois au même poste.
3. **Étapes** : le parcours est propre à chaque société (par défaut : nouvelle candidature, présélection, entretien, offre, embauché, refusé ; modifiable via l'API `/recruitment/stages`). Chaque étape est de type *active*, *embauché* ou *refusé*. Un **refus doit être motivé**. Chaque changement est historisé (ajout seul).
4. **Évaluations** : note de 1 à 5 et commentaire, en ajout seul ; la moyenne est affichée.
5. **Embauche** : action dédiée (matricule, date, **type de contrat choisi par vous**). Elle crée la fiche employé (service et poste repris de l'offre), fige la candidature et renvoie vers la fiche. Il faut aussi le droit de gestion des employés.

## Données personnelles

- Accès limité aux rôles RH ; tout est audité (`opening.*`, `application.*`, `candidate.anonymize`).
- **Anonymisation** (irréversible) d'un candidat dont aucune candidature n'est en cours : nom, courriel, téléphone, source, motifs, notes d'étape et commentaires sont effacés ; les candidatures, étapes et notes chiffrées restent pour les statistiques. Les candidats ne sont jamais supprimés.
- Aucune durée de conservation légale n'est supposée : à définir avec votre juriste selon la législation applicable, puis appliquer en anonymisant les candidats concernés.

## Non géré

Dépôt de CV et pièces jointes, publication d'offres sur des sites externes, envoi de courriels aux candidats, planification d'entretiens, formulaires de candidature publics, purge automatique par durée de conservation.
