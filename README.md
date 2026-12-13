# DeskWidgets

Widgets de bureau pour Windows 11, inspirés des widgets macOS : verre dépoli, coins arrondis,
animations douces. Légers, personnalisables, toujours là, et **locaux** : aucun compte
DeskWidgets, aucun serveur à nous, aucune télémétrie. Seuls la météo, la relance d'un album
Apple Music et le calendrier iCloud (si vous le connectez) contactent Internet.

![Icône](assets/icon.png)

## Widgets inclus

| Widget         | Ce qu'il fait                                                                                            |
| -------------- | -------------------------------------------------------------------------------------------------------- |
| Horloge        | Numérique ou analogique, secondes en option, fuseau horaire au choix                                     |
| Calendrier     | Mois en cours, numéros de semaine, et vos événements iCloud (lecture seule)                              |
| Météo          | Votre position (localisation Windows) ou une ville, prochaines heures et jours, cache 15 min, hors ligne |
| Musique        | Morceau en cours et commandes ; quand rien ne joue, vos derniers albums Apple Music, relancés en un clic |
| Batteries      | Batterie du PC et des appareils Bluetooth connectés (AirPods, casque, souris…)                           |
| Rappels        | Rappels ponctuels, quotidiens ou hebdomadaires, notification Windows avec « Reporter 5/10 min »          |
| Appels rapides | Favoris en un clic : téléphone (`tel:`), Microsoft Teams ou WhatsApp                                     |
| Système        | Processeur, mémoire, disque, batterie et débit réseau                                                    |
| Notes          | Bloc-notes enregistré automatiquement                                                                    |
| À faire        | Liste de tâches simple                                                                                   |

Chaque widget peut être ajouté plusieurs fois, avec ses propres réglages (thème, opacité,
couleur d'accent, taille du texte et options propres au widget).

## Installation

Téléchargez l'installeur depuis la page [Releases](../../releases) :

- `DeskWidgets_x.y.z_x64-setup.exe` (NSIS, recommandé, installation par utilisateur) ;
- `DeskWidgets_x.y.z_x64_fr-FR.msi` (MSI, pour un déploiement géré).

WebView2 est déjà présent sur Windows 11 ; l'installeur le télécharge sinon.

## Utilisation

Au premier lancement, la **galerie** s'ouvre : choisissez un ensemble de départ ou ajoutez les
widgets un par un. Ensuite, tout passe par l'icône DeskWidgets de la zone de notification :

- **clic gauche** : ouvre le gestionnaire (galerie, liste des widgets, réglages) ;
- **déplacer un widget** : faites-le glisser n'importe où, à tout moment ;
- **Mode édition** (ou `Ctrl+Alt+E` n'importe où) : redimensionnez les widgets par le coin
  inférieur droit, dupliquez, supprimez ou ouvrez leurs réglages ;
- **Tout masquer / afficher** ;
- **Quitter DeskWidgets**.

Réglages généraux : thème (système, sombre, clair), couleur d'accent, verre translucide (flou de
l'arrière-plan, activé par défaut), grille magnétique (libre par défaut), démarrage avec Windows,
épinglage au bureau (les widgets restent visibles après `Win+D`), mode jeu (widgets masqués
et mis en pause quand une application plein écran est au premier plan).

**Calendrier iCloud** : Apple ne propose pas de « connexion avec Apple » pour les applications
tierces. Créez un **mot de passe pour app** sur [appleid.apple.com](https://appleid.apple.com)
(Connexion et sécurité › Mots de passe pour app), puis saisissez-le avec votre identifiant
Apple dans Réglages › Comptes. Votre vrai mot de passe Apple n'est jamais demandé.

**Musique** : quand rien ne joue, le widget propose vos derniers albums Apple Music. Un clic
ouvre Apple Music en arrière-plan, lance l'album et réduit la fenêtre (environ 10 s si Apple
Music était fermé). Inutile de laisser Apple Music ouvert en permanence.

Les widgets restent au fond de la pile des fenêtres : ils ne passent jamais devant vos
applications, n'apparaissent ni dans la barre des tâches ni dans `Alt+Tab`.

## Confidentialité

Tout est stocké dans `%APPDATA%\com.deskwidgets.app` :

| Fichier / dossier | Contenu                                                                |
| ----------------- | ---------------------------------------------------------------------- |
| `config.json`     | Disposition et réglages (versionné, migré automatiquement)             |
| `reminders.json`  | Rappels                                                                |
| `data/<widget>/`  | Données de chaque widget (notes, tâches, favoris)                      |
| `cache/`          | Météo, derniers albums écoutés, événements iCloud (pour le hors ligne) |
| `deskwidgets.log` | Journal local (taille limitée)                                         |

Le mot de passe pour app iCloud est gardé dans le **Gestionnaire d'identification Windows**,
jamais dans ces fichiers. « Déconnecter » le supprime avec les événements en cache.

Accès réseau, tous faits par le processus Rust (l'interface n'a aucun accès réseau, CSP
stricte) :

- Météo : `api.open-meteo.com` et `geocoding-api.open-meteo.com` ; avec « Ma position », la
  position arrondie à environ 1 km est envoyée à Open-Meteo et, une fois, au géocodage inverse
  d'OpenStreetMap (`nominatim.openstreetmap.org`) pour le nom du lieu ;
- Musique : `itunes.apple.com/search` (album et artiste), seulement quand vous cliquez sur un
  album, pour trouver sa page Apple Music ;
- Calendrier : `caldav.icloud.com`, seulement si vous avez connecté un compte.

Le widget Appels rapides ne fait qu'ouvrir l'application d'appel choisie. Windows n'offre
aucune API publique pour lire les appels du téléphone : DeskWidgets n'affiche donc aucun
appel entrant.

## Développement

Prérequis : Windows 10/11, [Rust](https://rustup.rs) stable (MSVC), Node.js 24, WebView2.

```powershell
npm install          # installe aussi le correctif Preact (voir docs/DECISIONS.md)
npm run tauri dev    # lance l'application avec rechargement à chaud
```

Contrôles (exécutés aussi par la CI) :

```powershell
npm run typecheck; npm run lint; npm run format:check; npm test
cd src-tauri; cargo fmt --check; cargo clippy --all-targets -- -D warnings; cargo test
```

Installeurs NSIS et MSI : `npm run tauri build` (sortie dans
`src-tauri/target/release/bundle/`).

### Architecture

- **Rust (`src-tauri/src`)** : une fenêtre transparente par widget (`w-<id>`) et une fenêtre
  « gestionnaire » ; configuration, stockage, météo, musique (SMTC), rappels, système, intégration
  au bureau (`Win+D`, mode jeu). Le frontend n'appelle que des commandes typées.
- **Frontend (`src`)** : un seul bundle Preact ; chaque fenêtre lit `?instance=<id>` et charge
  son widget à la demande.
- **Sécurité** : capabilities distinctes pour les widgets et le gestionnaire (un widget ne peut
  pas modifier les réglages globaux), CSP stricte, `withGlobalTauri` désactivé,
  `freezePrototype` actif.

### Ajouter un widget

1. Créez `src/widgets/<id>/` avec trois fichiers :
   - `manifest.ts` : identité, tailles et schéma de réglages ;
     ```ts
     export default defineWidget({
       id: "hello",
       name: "Bonjour",
       description: "Un exemple.",
       icon: "", // glyphe Segoe Fluent Icons
       size: { min: { w: 160, h: 120 }, default: { w: 240, h: 160 }, max: { w: 600, h: 600 } },
       settings: { name: { kind: "text", label: "Nom", default: "monde" } },
     });
     ```
   - `Widget.tsx` : composant qui reçoit `{ instanceId, settings, active, editMode }`
     (`active` est faux quand le widget est masqué : arrêtez alors vos minuteurs) ;
   - `style.css`.
2. Ajoutez une ligne dans `src/widgets/registry.ts` :
   `entry(hello, () => import("./hello/Widget"))`.

Les données persistantes passent par `useStored(instanceId, "clé", valeurInitiale, validateur)`.
Aucun code du noyau n'est à modifier.

### Publier une version

Mettez à jour la version dans `package.json`, `src-tauri/Cargo.toml` et
`src-tauri/tauri.conf.json`, puis poussez un tag `vX.Y.Z` : GitHub Actions construit les
installeurs et crée une release en **brouillon** à relire et publier. La mise à jour
automatique est prévue mais désactivée (procédure dans `docs/DECISIONS.md`).

## Documentation

- [docs/DECISIONS.md](docs/DECISIONS.md) : choix techniques, essais et limites connues ;
- [docs/PERF.md](docs/PERF.md) : mesures de consommation.
