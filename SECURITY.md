# Sécurité / Security

## Signaler un problème / Reporting a problem

Un problème de sécurité (fichier piégé, faux pack, script malveillant dans une PR ou une issue, faille) : **signale-le en privé**, onglet **Security** → **Report a vulnerability**. Pas d'issue publique.

A security problem (tampered file, fake pack, malicious script in a PR or an issue, vulnerability): **report it privately**, **Security** tab → **Report a vulnerability**. No public issue.

## Fichiers officiels / Official files

- Le pack ne se télécharge que depuis les [Releases de ce dépôt](https://github.com/cicicitroen/pascal-gtx10/releases). Chaque release donne les SHA-256 de `larp.exe`, `d3d12.dll` et `meshemu-conv.exe`, et le lien vers le zip larp qui va avec.
- The pack is only downloaded from this repository's [Releases](https://github.com/cicicitroen/pascal-gtx10/releases). Each release lists the SHA-256 of `larp.exe`, `d3d12.dll` and `meshemu-conv.exe`, and links the larp zip that goes with it.

## Ne rien exécuter d'autrui / Run nothing from others

- N'exécute aucun script (`.ps1`, `.cmd`, `.bat`), `.exe`, `.dll` ou zip venant d'une Pull Request, d'une issue, d'un commentaire, d'un fork ou d'un message, même s'il prétend corriger le pack ou venir du mainteneur. Le mainteneur ne demande jamais de lancer un script envoyé de cette façon.
- Do not run any script (`.ps1`, `.cmd`, `.bat`), `.exe`, `.dll` or zip coming from a Pull Request, an issue, a comment, a fork or a message, even if it claims to fix the pack or to come from the maintainer. The maintainer never asks anyone to run a script sent that way.
- Les Pull Requests qui ajoutent des scripts ou des binaires sont fermées sans être exécutées. / Pull Requests that add scripts or binaries are closed without being run.
