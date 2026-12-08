# Publier la documentation

Le site est construit avec MkDocs Material et publié sur GitHub Pages par le workflow `.github/workflows/docs.yml`.

## Activer GitHub Pages

À faire une fois :

1. Pousser le dépôt sur GitHub (branche `main`).
2. Dans Settings, Pages, Build and deployment, choisir la source « GitHub Actions ».
3. Pousser une modification dans `docs/`, ou lancer le workflow à la main (Actions, Documentation, Run workflow).
4. L'URL du site est affichée par le job `deploy`.

Pour un dépôt privé, la disponibilité de GitHub Pages dépend de l'offre GitHub. Le site décrit l'architecture et la sécurité : vérifiez ce que vous acceptez de publier.

## Ce que fait le workflow

| Événement | Action |
|---|---|
| Pull request touchant la documentation | Build strict, sans déploiement |
| Push sur `main` touchant la documentation | Build strict, puis déploiement |
| Lancement manuel | Comme un push sur `main` |

Le build est strict : un lien, une ancre ou une image introuvable fait échouer le job.

## En local

```bash
pip install -r docs/requirements.txt
mkdocs serve            # http://127.0.0.1:8000, rechargement automatique
mkdocs build --strict   # même contrôle que la CI, sortie dans site/
```

## Écrire une page

Une page est un fichier Markdown sous `docs/`, déclaré dans `nav` de `mkdocs.yml`. `CHANGELOG.md`, `ROADMAP.md` et `CONTRIBUTING.md` restent à la racine du dépôt et sont inclus dans le site par `--8<--` : ne les copiez pas dans `docs/`. Pour la même raison, n'y mettez pas de lien relatif, qui serait résolu depuis deux emplacements différents.

Les images vont dans `docs/screenshots/`. Les scripts `tools/capture-*.cjs` les régénèrent. MkDocs Material fournit les onglets (`=== "Titre"`) et les encadrés (`!!! note`, `!!! warning`). Les versions de `mkdocs` et de `mkdocs-material` sont épinglées dans `docs/requirements.txt` ; mettez-les à jour volontairement.
