# Emplacement du moteur Mole embarqué

Ce dossier reçoit, au moment du build, la copie épinglée de Mole CLI (branche `windows`)
produite par `scripts/fetch-mole.ps1`. Il est copié tel quel dans l'installateur
(ressource `mole/`). Sans ce contenu, Bizave Cleaner fonctionne avec son moteur natif
et signale Mole comme « non embarqué ».

Voir `vendor/mole/README.md` pour la provenance et la licence.
