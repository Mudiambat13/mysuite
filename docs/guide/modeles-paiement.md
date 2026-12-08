# Modèles d'import et d'export de paiement

Écran : **Paie → Modèles de paiement** (lecture : `compensation_read`, gestion : `compensation_manage`).

![Modèles de paiement](../screenshots/48-modeles-de-paiement.png)

MySuite **n'impose aucun format bancaire** : le CSV par défaut est générique et chaque établissement financier ou opérateur Mobile Money dispose de ses propres modèles, définis par la société.

## Modèles d'export

Choisis dans la carte *Ordres de paiement* d'une paie validée ou clôturée. Réglages : séparateur (`,` `;` tabulation `|`), ligne d'en-tête, séparateur décimal, décimales (0 à 4), BOM UTF-8, fins de ligne CRLF, modes exportés, nom de fichier (`{period}`, `{template}`) et **colonnes** (en-tête + source : matricule, nom, mode, banque/opérateur, compte, titulaire, net, devise, référence, période, fin de période, n° de ligne, ou valeur fixe). Les valeurs commençant par `=`, `+`, `-`, `@` sont neutralisées (injection de formule).

## Modèles d'import

Chargent des coordonnées de paiement depuis un fichier fourni par la banque ou l'opérateur : séparateur, en-tête ou non, colonnes désignées par nom d'en-tête ou par position (à partir de 1), correspondance libellé → mode, mode et banque/opérateur par défaut. Le panneau d'import propose une **simulation** puis l'import : *tout ou rien*, une ligne en erreur annule l'ensemble (erreurs listées par ligne, comptes masqués dans l'aperçu), 1 Mo et 5 000 lignes maximum, date d'effet obligatoire.

## Versions

Un modèle est **versionné et immuable** : modifier = créer une nouvelle version sous le même nom ; l'ancienne peut être archivée, jamais supprimée. Audit : `payment_template.create`, `payment_template.archive`, `payment_details.import`, `payroll.payments_export` (modèle utilisé).
