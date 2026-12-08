# Notifications

La **cloche** de l'en-tête affiche le nombre de notifications non lues (actualisé toutes les minutes) et ouvre la liste. Cliquer une notification la marque lue et ouvre l'écran concerné.

## Qui est notifié, et quand

| Événement | Destinataires |
|---|---|
| Demande de congé ou note de frais soumise | Responsable direct, admin RH, gestionnaire RH (sauf l'auteur) |
| Congé ou note de frais décidé | L'employé concerné |
| Note de frais approuvée | Admin RH et paie (« à rembourser ») |
| Note de frais remboursée | L'employé concerné |
| Heures supplémentaires, avance/prêt ou rappel de salaire saisi | Admin RH et paie (sauf l'auteur) : une autre personne doit approuver |

## Confidentialité

Le texte est volontairement **général** (jamais de montant, de motif ni de donnée sensible) : le détail est sur l'écran concerné, où les droits habituels s'appliquent. Chacun ne voit que ses propres notifications, dans la société active.

## Limites

Pas de notification poussée (navigateur ou mobile). L'envoi est « au mieux » : un échec est journalisé et n'empêche jamais l'action métier. Pas de purge automatique des anciennes notifications.

## Courriel (facultatif)

Si le serveur a un SMTP configuré (`SMTP_HOST`, `SMTP_FROM`, `APP_BASE_URL`, voir [Configuration](../demarrage/configuration.md)), chaque utilisateur peut cocher **« Me prévenir aussi par courriel »** en haut de la page Notifications. C'est **désactivé par défaut** et propre à chaque utilisateur et à chaque société.

- Le courriel reprend seulement le titre général et un lien vers l'application : jamais de montant, de motif ni de nom.
- Il part dans une tâche détachée : l'action métier n'attend jamais le serveur de messagerie, et un échec d'envoi est seulement journalisé.
- Sans SMTP, la préférence est enregistrée mais rien n'est envoyé (la page l'indique).
- Seuls les comptes actifs reçoivent des courriels.
