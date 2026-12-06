# Bizave Cleaner

Utilitaire de maintenance et de nettoyage **gratuit, local et hors ligne** : aucun compte, aucune
publicité, aucune télémétrie. Interface React/Tailwind animée, Core Rust, empaquetage Tauri 2.

> Statut : première version Windows (v0.1). macOS et Linux sont prévus par l'architecture
> (`src-tauri/src/platforms/`) mais renvoient des capacités vides tant qu'ils ne sont pas validés.

## Fonctionnalités

| Page | Ce qui est fait |
|---|---|
| Accueil | Disque système, CPU/RAM en direct, analyse rapide sans suppression, dernière opération |
| Nettoyage | Temporaires (utilisateur, Windows), caches navigateurs et shaders, rapports d'erreurs, téléchargements Windows Update |
| Applications | Inventaire (registre), désinstalleur officiel, recherche de résidus (dossiers au nom exact) envoyés à la Corbeille |
| Stockage | Analyse de lecteurs ou dossiers, navigation par niveaux, « Afficher dans l'Explorateur » — aucune suppression |
| Système | CPU par cœur, mémoire, réseau, processus ; vider le cache DNS ; accès aux outils Windows |
| Développement | Caches npm, Yarn, pip, Go, NuGet (HTTP), Cargo, Gradle, VS Code ; artefacts de projets (`node_modules`, `target`…) |
| Historique | Journal SQLite local : estimé vs réellement traité, échecs détaillés |
| Paramètres | Thème clair/sombre/système, FR/EN, animations réduites, Corbeille par défaut, exclusions, profils, moteurs |

## Sécurité (cahier §7)

- **Analyse obligatoire** avant toute suppression ; aucun nettoyage à l'installation ou au lancement.
- Le Core conserve le plan ; l'interface n'envoie qu'un **identifiant de plan** + sélection/exclusions.
  Une catégorie absente du plan ne peut pas être exécutée. Les plans expirent après 30 min.
- **Revalidation de chaque élément** juste avant suppression : taille et date identiques à l'analyse,
  parent réel (résolu) toujours sous la racine, pas de lien symbolique ni de jonction, fichier témoin
  présent pour les artefacts (`package.json`, `Cargo.toml`…). Tout écart → élément conservé.
- Les liens et jonctions ne sont jamais suivis ; la suppression récursive retire le lien, pas sa cible.
- Dossiers protégés (profil, Documents, Bureau, Windows, Program Files, racines de lecteur…) jamais supprimés.
- **Corbeille par défaut** ; mode définitif signalé comme irréversible. Annuler n'est pas restaurer.
- **Élévation ciblée** : l'interface n'est jamais administrateur. Les catégories admin sont confiées
  à une instance relancée via UAC, qui n'accepte que des fichiers sous des racines système codées en dur.
- Aucune IPC générique ni concaténation shell : commandes typées, arguments fixes.
- Désinstallation : seul l'identifiant transite ; la commande est relue dans le registre.

## Mole

Audit de la documentation amont (branche `windows`, 6 décembre 2026) : CLI PowerShell + outils Go.
`clean`, `purge`, `uninstall`, `optimize` n'offrent ni sortie structurée ni mode non interactif
documenté, et ne garantissent pas une exécution limitée au plan présenté. Conformément au cahier,
**ces commandes restent désactivées** et affichées comme telles dans Paramètres → Moteurs.
Activé : version, aperçu `mo clean --dry-run` (lecture seule) et `mo history --json`.

Mole n'est **pas encore embarqué** dans ce dépôt. Pour l'embarquer à un commit épinglé :

```powershell
./scripts/fetch-mole.ps1 -Commit <sha-40-caractères>
```

Le script écrit `PROVENANCE.json` (empreintes SHA-256) ; l'application refuse d'exécuter un moteur
dont un fichier ne correspond pas. Une installation locale (`%LOCALAPPDATA%\Programs\mole-cli`)
n'est utilisée que si l'option correspondante est activée dans Paramètres.

## Développement

Prérequis Windows : Node.js 20+, Rust stable (MSVC), **Visual Studio Build Tools** (charge
« Développement Desktop en C++ » + SDK Windows), WebView2 (inclus dans Windows 11).

```powershell
npm install
npm run tauri dev      # application de bureau
npm run dev            # interface seule dans un navigateur (données simulées, signalées)
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build    # installateurs .exe (NSIS) et .msi
```

## Arborescence

```text
src/                 Interface React (components, pages, layouts, themes, lib)
src-tauri/src/
  core/              Erreurs typées, tâches/annulation, contrat de données (schéma v1)
  engines/           Trait MaintenanceEngine ; native/ (scan, exécution, tests) ; mole/
  platforms/         windows/ (implémenté), macos/ et linux/ (prévus)
  security/          Garde-fous de chemins, suppression sans suivi de liens
  apps/ analyzer/ system/ data/   Applications, stockage, surveillance, SQLite
  elevated.rs        Assistant UAC borné
scripts/fetch-mole.ps1   Épinglage et provenance de Mole
vendor/mole/         Licence et provenance du moteur embarqué
```

## Licence

Licence envisagée : GPL-3.0-or-later (à confirmer avant publication). Mole CLI est sous GPL-3.0 ;
Bizave Cleaner est un projet indépendant, sans lien avec Mole App, et n'en réutilise pas le code.
Avant toute redistribution : ajouter le texte officiel de la GPL-3.0 dans `LICENSE`, inclure la
licence et la provenance de Mole, et fournir le code source correspondant.
