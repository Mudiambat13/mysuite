# Contribuer

## Mettre en place l'environnement

Voir `docs/developpement/environnement.md`. Avant d'ouvrir une demande de fusion, ces commandes doivent passer :

```bash
cd backend
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --workspace --locked      # DATABASE_URL requis

cd ../frontend
npm run lint && npm run typecheck && npm test && npm run build
```

La CI exécute en plus `cargo audit`, `cargo deny check` et `npm audit`.

## Ce qu'une modification doit contenir

Une fonctionnalité arrive avec sa migration SQL, son code, ses tests et sa documentation. Une migration ne doit pas détruire de données sans stratégie de sauvegarde préalable. Les migrations se numérotent à la suite dans `backend/migrations/` ; ne modifiez jamais une migration déjà publiée.

Pour ajouter un module de bout en bout, suivre `docs/developpement/ajouter-un-module.md`.

## Règles de code

**Isolation des sociétés.** Toute requête métier filtre par le `tenant_id` de la session (extracteur `Auth`), jamais par une valeur fournie par le client. Une nouvelle table métier porte `tenant_id`, une contrainte `UNIQUE (id, tenant_id)` et des clés étrangères composites `(id, tenant_id)`.

**Autorisations.** Le handler appelle `auth.require(Permission::…)` ou vérifie la permission explicitement. Ajoutez un test d'accès refusé et un test d'isolation entre deux sociétés.

**SQL.** Toujours paramétré avec `.bind(…)`. Aucune donnée utilisateur n'est concaténée dans une requête.

**Montants.** `Decimal` partout, jamais de flottants. Les règles de paie sont versionnées et couvertes par des tests ; aucun taux légal n'est écrit dans le code.

**Audit.** Une action sensible appelle `audit::record` dans la même transaction que la modification.

**Frontend.** TypeScript strict, pas de `any`, pas de logique métier dans les composants. Chaque liste gère les états de chargement, d'erreur et de liste vide.

**Données de test.** Aucune donnée personnelle réelle dans les fixtures ni dans les tests.

## Documentation

Les pages vivent dans `docs/`. Le build est strict : un lien ou une ancre cassés font échouer `mkdocs build --strict`. Voir `docs/developpement/documentation.md`.
