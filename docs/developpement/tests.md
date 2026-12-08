# Tests et qualité

## Backend

```bash
cd backend
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
DATABASE_URL=postgres://mysuite:mysuite@localhost:5432/mysuite cargo test --workspace --locked
```

Les tests d'intégration sont dans `crates/app/tests/api.rs`. Ils utilisent `#[sqlx::test]` : chaque test obtient une base vide avec les migrations appliquées, donc `DATABASE_URL` doit être défini et son rôle autorisé à créer des bases. Les tests unitaires couvrent notamment le moteur de paie, la matrice de permissions, le TOTP (vecteurs de la RFC 6238) et la rotation de la clé MFA.

Une fonctionnalité doit avoir au moins un test pour le cas nominal, un pour l'accès refusé, un pour l'isolation entre deux sociétés et, si elle écrit dans l'audit, une vérification de l'entrée d'audit.

### Stockage S3

Le test de migration des pièces vers S3 ne s'exécute que si un service S3 local est joignable. Il lit `S3_TEST_ENDPOINT`, `S3_TEST_BUCKET` (le bucket doit exister), `S3_TEST_ACCESS_KEY` et `S3_TEST_SECRET_KEY`. La CI utilise `moto_server` :

```bash
pip install 'moto[server]' boto3
moto_server -p 5555 &
python -c "import boto3;boto3.client('s3',endpoint_url='http://127.0.0.1:5555',aws_access_key_id='ak',aws_secret_access_key='sk',region_name='us-east-1').create_bucket(Bucket='mysuite-test')"
S3_TEST_ENDPOINT=http://127.0.0.1:5555 S3_TEST_BUCKET=mysuite-test S3_TEST_ACCESS_KEY=ak S3_TEST_SECRET_KEY=sk cargo test --workspace --locked
```

Moto ne vérifie pas les signatures S3 : ce test valide la logique (envoi, relecture, empreinte), pas l'authentification auprès d'un vrai service.

## Frontend

```bash
cd frontend
npm run lint && npm run typecheck && npm test && npm run build
```

Les tests utilisent Vitest et Testing Library, avec jsdom.

## Parcours dans un navigateur

Les scripts `tools/capture-*.cjs` pilotent un navigateur avec Playwright contre une API et un serveur Vite locaux alimentés par `seed-demo`. Ils vérifient quelques parcours (pointage, badgeuses, MFA…) et régénèrent les images de `docs/screenshots/`. Ils ne font pas partie de la CI.

```bash
cd frontend
NODE_PATH=$(npm root -g):$(pwd)/node_modules node ../tools/capture-security.cjs
```

## Intégration continue

`.github/workflows/ci.yml` exécute, pour le backend : fmt, clippy, tests (avec PostgreSQL et un faux S3), `cargo audit` et `cargo deny check`. Pour le frontend, sur Node 22.12 et 24 : lint, typecheck, tests, build, `npm audit` et `npm audit signatures`. Un job produit les SBOM CycloneDX. Les actions GitHub sont épinglées par SHA.
