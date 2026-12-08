# Hébergement sur Fedora Server (à la maison)

Guide pour un **essai** sur un serveur domestique. Fedora utilise **Podman** (sans démon Docker), **firewalld** et **SELinux** (laissé activé). Ces commandes n'ont pas pu être exécutées sur Fedora depuis l'environnement de développement : suivez-les pas à pas et signalez toute erreur.

!!! warning "Avant de mettre de vraies données"
    Un serveur à la maison n'est pas un hébergement de production : coupures de courant et d'Internet, disque unique, adresse IP changeante. Pour l'essai, utilisez des données fictives. Pour de vraies fiches de paie : onduleur, disque chiffré, sauvegardes hors du serveur testées, et règles de paie validées (voir la feuille de route).

## 1. Préparer le serveur

```bash
sudo dnf upgrade -y
sudo dnf install -y podman podman-compose git firewalld
sudo systemctl enable --now firewalld
sudo systemctl enable --now podman-restart.service   # relance les conteneurs « restart: unless-stopped » au démarrage
```

Copiez le projet (par exemple `scp mysuite.zip` puis `unzip`) dans `/opt/mysuite`.

## 2. Configurer

```bash
cd /opt/mysuite
cp .env.example .env
chmod 600 .env
```

Modifiez `.env` :

- `POSTGRES_PASSWORD` : mot de passe fort, **le même** dans `DATABASE_URL`.
- `MFA_ENCRYPTION_KEY` : `openssl rand -hex 32`. **Sauvegardez cette clé** hors du serveur (sans elle, le MFA des comptes est perdu).
- `MYSUITE_ADMIN_PASSWORD` : mot de passe fort de l'administrateur plateforme.
- Essai en réseau local (HTTP) : laissez `SITE_ADDRESS=:80` et `COOKIE_SECURE=false`, `HTTP_PORT=8081`.
- Accès par un nom de domaine (HTTPS) : voir l'étape 5, avec `COOKIE_SECURE=true`.

## 3. Démarrer

```bash
sudo podman compose up -d --build     # première construction : plusieurs minutes (compilation Rust)
sudo podman compose ps
sudo podman compose exec api mysuite create-admin
```

Les noms d'images sont qualifiés (`docker.io/library/...`) : Podman n'ouvre donc aucune invite de choix de registre. Les migrations s'appliquent au démarrage.

Démarrage automatique au boot :

```bash
sudo install -m 644 deploy/fedora/mysuite.service /etc/systemd/system/mysuite.service
sudo systemctl daemon-reload
sudo systemctl enable --now mysuite
```

## 4. Pare-feu (réseau local)

```bash
sudo firewall-cmd --permanent --add-port=8081/tcp      # HTTP_PORT de l'essai
sudo firewall-cmd --reload
```

Depuis un autre appareil du réseau : `http://IP-DU-SERVEUR:8081`. Fixez l'adresse IP du serveur (réservation DHCP dans le routeur). **N'ouvrez jamais** le port 5432 (PostgreSQL) : il n'est de toute façon pas publié.

SELinux : aucun bind mount n'est utilisé (volumes nommés), donc rien à configurer. Si vous ajoutez un dossier monté, suffixez-le par `:Z`. Ne désactivez pas SELinux ; en cas de blocage, `sudo ausearch -m avc -ts recent` indique la cause.

## 5. Accès depuis Internet (facultatif)

À Kolwezi, beaucoup d'abonnements Internet sont derrière un **CGNAT** (pas d'adresse IP publique : l'ouverture de ports ne marchera pas). Dans ce cas, ou pour ne rien exposer :

| Option | Principe | Quand |
|---|---|---|
| **Tailscale** | Réseau privé chiffré ; seuls vos appareils joignent le serveur, rien n'est ouvert | Essai personnel ou petite équipe : le plus simple et le plus sûr |
| **Cloudflare Tunnel** | Le serveur se connecte à Cloudflare, qui publie un nom de domaine en HTTPS ; aucun port à ouvrir | Accès public sans IP publique ; le trafic passe par un tiers |
| **Redirection de ports** | Ports 80 et 443 de la box vers le serveur, nom de domaine (DDNS si IP changeante) | Seulement avec une IP publique fixe ou DDNS |

Avec un nom de domaine qui pointe vers le serveur (redirection de ports) : dans `.env`, `SITE_ADDRESS=rh.exemple.cd`, `HTTP_PORT=80`, `HTTPS_PORT=443`, `COOKIE_SECURE=true`, `APP_BASE_URL=https://rh.exemple.cd` ; puis

```bash
sudo firewall-cmd --permanent --add-service=http --add-service=https && sudo firewall-cmd --reload
sudo podman compose up -d
```

Caddy obtient et renouvelle seul le certificat (ports 80 et 443 joignables depuis Internet). Avec Tailscale ou un tunnel, gardez `SITE_ADDRESS=:80` côté serveur : le chiffrement est assuré par le tunnel, et avec un tunnel HTTPS public réglez `COOKIE_SECURE=true`.

Limite de débit : l'API la gère par adresse IP via `X-Forwarded-For` ; derrière un tunnel, toutes les requêtes peuvent sembler venir de la même adresse. Pour un essai, c'est sans conséquence.

## 6. Sauvegardes

```bash
sudo install -m 644 deploy/fedora/mysuite-backup.service deploy/fedora/mysuite-backup.timer /etc/systemd/system/
sudo systemctl daemon-reload && sudo systemctl enable --now mysuite-backup.timer
sudo deploy/fedora/backup.sh        # essai immédiat → /var/backups/mysuite
```

Sauvegarde quotidienne à 02 h 30, 14 jours conservés (`KEEP_DAYS`), archive vérifiée à la création. **Copiez-les hors du serveur** (autre disque, autre machine) avec chiffrement, et sauvegardez `.env` à part. Testez une restauration (voir [Sauvegarde et restauration](backup-restore.md)) sur une base vide avant de faire confiance au dispositif.

## 7. Entretien

```bash
sudo dnf install -y dnf-automatic && sudo systemctl enable --now dnf-automatic-install.timer   # correctifs système
sudo podman compose logs -f api            # journaux
curl -s http://localhost:8081/health/ready # état
# Mise à jour de l'application : remplacer le dossier (garder .env), puis
sudo podman compose up -d --build
```

Sécurité du serveur : SSH par clés uniquement (`PasswordAuthentication no`), mises à jour automatiques, disque chiffré (LUKS) si le serveur peut être volé, accès administrateur limité.

## Dépannage

| Symptôme | Piste |
|---|---|
| `podman compose` introuvable ou sans fournisseur | `sudo dnf install podman-compose` |
| Page inaccessible depuis le réseau | Pare-feu (`firewall-cmd --list-all`), port correct, IP du serveur |
| Connexion impossible alors que la page s'affiche | `COOKIE_SECURE=true` en HTTP simple : repasser à `false` pour l'essai local |
| `permission denied` sur un volume | SELinux : `ausearch -m avc -ts recent` ; ne pas le désactiver |
| Démarrage lent la première fois | Compilation Rust (5 à 15 min selon la machine) |
| Conteneurs arrêtés après redémarrage | `systemctl is-enabled podman-restart mysuite` |
