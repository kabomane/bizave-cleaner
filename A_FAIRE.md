# Bizave Cleaner — reste à faire

État au 12/12/2026 : **0.2.3 publiée** (version portable seule, compilée en local avec
`./scripts/release.ps1`).

## 1. Après la publication

- [ ] Depuis la 0.2.2 portable, vérifier que Paramètres → Mises à jour propose bien la 0.2.3
      et que la mise à jour s'applique (remplacement de l'exe, relance).

## 2. À tester sur le vrai PC (vérifié seulement en aperçu simulé)

- [ ] **Sélecteur de disque** : une clé USB et un disque secondaire apparaissent, et le
      changement de disque change les catégories.
- [ ] **Corbeille du disque** : C: et une clé USB. Elle ne doit vider que la Corbeille de
      l'utilisateur courant.
- [ ] **Fichiers parasites** sur un disque externe : `.DS_Store`, fichiers `._`, `Thumbs.db`,
      `FOUND.000`. Les dossiers devenus vides doivent rester en place.
- [ ] **Désinstallation** d'une application NSIS ou Inno Setup : plus de faux « toujours
      installée », la liste se met à jour et le bouton « Vérifier à nouveau » fonctionne.
- [ ] **Analyse Mole** depuis la version portable : plus d'erreur `\\?\`.

## 3. Fonctions Mole pas encore intégrées

- [ ] `clean --system` : nettoyage système avec élévation administrateur.
- [ ] Options `--gpu-shaders` et `--game-media`.
- [ ] Liste d'exclusions de Mole (« whitelist ») modifiable depuis Bizave.
- [ ] Historique Mole : prêt côté moteur, non affiché dans la page Historique.
- [ ] `purge` et `uninstall` via Mole : examiner d'abord ce que donne leur aperçu (dry-run).
- [ ] Plus tard, comme convenu : `optimize` et `installer`.

## 4. Ménage et divers

- [ ] Profils : retirés de l'interface, mais il reste les commandes Rust (`list_profiles`,
      `save_profile`, `delete_profile`), la table SQLite et les clés de traduction
      `clean.profile.*` / `settings.profiles.*`. À supprimer.
- [ ] Le texte du dry-run brut de Mole (`settings.engine.preview.*`) et la commande
      `mole_preview` ne servent plus côté interface. À supprimer ou à réutiliser.
- [ ] `fetch-mole.ps1` réécrit `vendor/mole/PROVENANCE.json` avec une mise en forme différente
      sous PowerShell 7. Le script de publication restaure le fichier si la version de Mole
      n'a pas changé ; le mieux serait de fixer la mise en forme dans `fetch-mole.ps1`.
- [ ] Signature de code, pour que Windows n'affiche plus d'alerte : demander SignPath
      Foundation (gratuit pour un dépôt public).
