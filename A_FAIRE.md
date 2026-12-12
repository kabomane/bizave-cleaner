# Bizave Cleaner — reste à faire

État au 12/12/2026 : la 0.2.3 est codée, testée (27 tests Rust, typecheck) et commitée **en local
seulement** (3 commits sur `main`, non poussés, pas de tag `v0.2.3`). Dernière version publiée : 0.2.2.

## 1. Publier la 0.2.3

- [ ] Fermer Codex et l'Explorateur sur le dossier du projet, puis supprimer le dossier
      `release\` à la racine. Il est bloqué (accès refusé, même en lecture) par un autre
      programme ; un redémarrage du PC le libère sinon. Il est ignoré par git, il ne gêne que
      le ménage.
- [ ] Lancer la publication depuis PowerShell, à la racine du projet :

  ```powershell
  ./scripts/release.ps1
  ```

  Le script :
  - récupère Mole ;
  - lance le typecheck et les tests ;
  - compile avec `tauri build --no-bundle` ;
  - assemble le zip dans `src-tauri\target\portable-release\` ;
  - pose le tag `v0.2.3`, pousse `main` et le tag, puis crée la version GitHub (zip portable
    et `SHA256SUMS.txt`).

  Pour compiler sans publier : `./scripts/release.ps1 -NoPublish`.
- [ ] Vérifier sur GitHub que la version contient `BizaveCleaner-0.2.3-x64-portable.zip` et
      `SHA256SUMS.txt`.
- [ ] Depuis la 0.2.2 portable, vérifier que Paramètres → Mises à jour propose bien la 0.2.3
      (le dépôt est public, la détection doit fonctionner).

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
