# Décisions techniques

Ce document explique les choix faits pendant le développement, les essais écartés et les
limites connues. Règle suivie : en cas d'ambiguïté, l'option la plus simple et la plus durable.

## Architecture

- **Une fenêtre Tauri par widget** (`w-<id>`), transparente, sans décoration, sans ombre,
  `alwaysOnBottom`, hors barre des tâches. Plus une fenêtre normale « gestionnaire »
  (`manager`). Un seul bundle frontend : chaque fenêtre lit `?instance=<id>` et charge son
  widget à la demande (import dynamique depuis `src/widgets/registry.ts`).
- **Le noyau ne connaît aucun widget.** Un widget = un dossier (`manifest.ts`, `Widget.tsx`,
  `style.css`) + une ligne dans le registry. Les réglages sont décrits par un schéma typé
  (`core/schema.ts`) : le formulaire du gestionnaire et la validation en sont dérivés.
- **Le frontend ne fait aucun appel réseau.** Météo, musique, rappels, système et stockage
  passent par des commandes Rust typées ; les changements remontent par des événements
  (`config://changed`, `runtime://changed`, `media://changed`, `reminder://*`).
- **Commandes qui créent des fenêtres en `async`.** Une commande Tauri synchrone s'exécute
  sur le thread principal ; y créer une WebView bloque l'application sous Windows.

## Sécurité

- **Capabilities par fenêtre** : `capabilities/widget.json` (fenêtres `w-*`) et
  `capabilities/manager.json`. Un widget peut lire la configuration, se déplacer, se
  dupliquer ou se supprimer, mais pas modifier les réglages globaux ni masquer les autres
  (vérifié : `update_global` et `set_hidden` sont refusés depuis un widget).
- **CSP stricte** (`script-src 'self'`, `style-src 'self'`, `connect-src` limité à l'IPC),
  `withGlobalTauri: false`, `freezePrototype: true`.
- **`freezePrototype` et Preact.** Preact copie les props avec une fonction `assign()` qui
  écrit la clé `constructor` ; avec un `Object.prototype` gelé, cette écriture lève
  « Cannot assign to read only property 'constructor' ». Plutôt que de désactiver la
  protection, `scripts/patch-preact.mjs` (exécuté en `postinstall`) remplace cette écriture
  par `Object.defineProperty`. Le script est idempotent, échoue bruyamment si le motif
  n'est plus trouvé, et Preact est figé en version exacte (10.29.8) : toute montée de version
  doit être vérifiée avec ce script.
- **Stockage** : `store_get` / `store_set` n'acceptent que des segments `[a-z0-9_-]` (pas de
  traversée de chemins), 4 Mo maximum par valeur.

## Fenêtres et bureau

- **Alt-Tab** : `skipTaskbar` ne suffit pas. tao réapplique `WS_EX_APPWINDOW` à l'affichage,
  ce qui fait apparaître la fenêtre dans Alt-Tab. Un sous-classement (`WM_STYLECHANGING`)
  force `WS_EX_TOOLWINDOW` et retire `WS_EX_APPWINDOW`. Le sous-classement doit être posé
  depuis le thread propriétaire de la fenêtre (`run_on_main_thread`).
- **Coins et bordure** : `DWMWCP_DONOTROUND` et `DWMWA_BORDER_COLOR = DWMWA_COLOR_NONE`
  suppriment l'arrondi et la bordure 1 px de Windows 11 ; l'arrondi de 22 px est dessiné
  en CSS sur une fenêtre transparente.
- **Pas de vrai flou en v1.** L'effet `acrylic` de Windows (`windowEffects`) a été testé
  (option « expérimentale » dans les réglages) : DWM peint la matière sur **tout le rectangle**
  de la fenêtre, donc les coins arrondis CSS laissent apparaître des coins carrés gris, et le
  rendu sur le fond d'écran est un gris uniforme plutôt qu'un flou. Option conservée, désactivée
  par défaut ; le rendu par défaut est un verre opaque à 90-93 % avec dégradé et bordure
  intérieure.
- **Win+D (« Afficher le bureau »)**. Win+D met la fenêtre du bureau (Progman) au-dessus de
  toutes les applications, ce qui recouvrait les widgets.
  - _Essai 1, écarté : faire de Progman le propriétaire des widgets._ Les widgets restaient
    bien visibles, mais Windows transmet alors l'activation de Progman à sa « dernière fenêtre
    possédée active », c'est-à-dire un widget, même avec `WS_EX_NOACTIVATE` (essai 2). Le
    bureau n'est plus au premier plan, Windows considère « Afficher le bureau » terminé et le
    second Win+D ne restaure plus les fenêtres. Inacceptable.
  - _Re-parentage sous WorkerW (méthode des fonds d'écran animés)_ : non retenu, car une
    WebView2 transparente en fenêtre enfant n'est pas fiable et la hiérarchie WorkerW a changé
    dans Windows 11 24H2.
  - _Solution retenue_ : un hook `EVENT_SYSTEM_FOREGROUND` (`desktop.rs`). Quand le bureau
    passe au premier plan **sans aucune fenêtre d'application au-dessus de lui** (vrai Win+D),
    les widgets passent temporairement en `HWND_TOPMOST`, sans activation. Dès qu'une vraie
    application reprend le premier plan, ils retournent tout au fond. La barre des tâches, les
    toasts et le menu Démarrer, qui prennent brièvement le premier plan, sont ignorés.
    Un simple clic sur le bureau alors que des fenêtres sont ouvertes ne fait rien remonter.
  - Vérifié avec de vrais appuis sur Win+D : widgets visibles sur le bureau affiché, puis
    fenêtres restaurées par le second Win+D, widgets de nouveau derrière.
  - L'option « Épingler au bureau » est activée par défaut (migration de configuration v3 :
    jusqu'en v2 ce réglage n'avait aucun effet).
- **Mode jeu** : sur chaque changement de premier plan, puis de nouveau 2 s plus tard (les jeux
  passent souvent en plein écran juste après), les widgets sont masqués et mis en pause si
  `SHQueryUserNotificationState` signale du D3D exclusif ou une présentation, ou si la fenêtre
  au premier plan, non maximisée, couvre tout son écran (plein écran fenêtré). Les fenêtres
  maximisées ne comptent pas. Vérifié avec une fenêtre de test sans bordure plein écran.
  Limite : tous les widgets sont suspendus, y compris ceux d'un autre écran.
- **Pause du rendu** : une fenêtre masquée ne fait pas passer `document.visibilityState` à
  `hidden` dans WebView2 (vérifié). Les widgets se fient donc à l'état d'exécution envoyé par
  Rust (`useActive` : visible, non masqué, non suspendu) pour arrêter leurs minuteurs.
  Les minuteurs sont alignés sur la seconde ou la minute (`setTimeout`, pas de `setInterval`).

## Configuration et disposition

- `config.json` avec `schemaVersion` (actuellement 3) et migrations successives v0 → v1 → v2
  → v3, testées. Lecture tolérante instance par instance ; un fichier illisible ou d'une
  version future est mis de côté (`config.json.bad-<horodatage>`) au lieu d'être écrasé.
- Écriture atomique (fichier temporaire, `sync_all`, `rename`) avec un délai de 400 ms pour
  regrouper les rafales de modifications ; écriture immédiate à la fermeture.
- Positions **relatives à l'écran** (nom du moniteur + coordonnées logiques + facteur d'échelle
  au moment de l'enregistrement). Si l'écran a disparu, le widget est replacé sur l'écran
  principal, dans la zone de travail.
- La géométrie n'est enregistrée qu'en mode édition, pour qu'un changement d'écran ou de DPI
  n'écrase pas la disposition.
- **Non testé en conditions réelles : multi-écrans à DPI mixtes.** Pendant le développement,
  un seul écran (2560×1600 à 150 %) était branché : le second écran présent au départ a été
  déconnecté, ce qui a seulement permis de vérifier le repli vers l'écran principal. Les calculs
  de conversion et de repli sont couverts par des tests unitaires (`layout.rs`).

## Widgets

- **Météo** : Open-Meteo (gratuit, sans clé). Géocodage puis prévisions, cache disque de
  15 min par ville et unité ; hors ligne, la dernière réponse est affichée comme périmée.
  « Ville, CC » (code pays) lève les ambiguïtés (« Paris, US »).
- **Musique** : Windows SMTC (`GlobalSystemMediaTransportControlsSessionManager`), piloté par
  événements, sans sondage. Apple Music envoie « Artiste — Album » dans le champ artiste :
  séparé quand l'album est vide. Pochette lue en mémoire (3 Mo maximum) et envoyée en data URL.
- **Rappels** :
  - Heures stockées en **heure murale locale** (`NaiveDateTime`) : « 8 h tous les jours »
    reste 8 h après un changement d'heure.
  - Planificateur Rust (tokio) qui dort jusqu'à la prochaine échéance (au plus 60 s) et
    se réveille dès qu'un rappel change. Les rappels manqués pendant que l'app était fermée
    sont annoncés au démarrage (« en retard » au-delà de 2 min).
  - Toasts WinRT avec actions (« Reporter 5 min », « Reporter 10 min », « OK »). Pour une app
    non empaquetée, l'AppUserModelId `com.deskwidgets.app` est enregistré dans
    `HKCU\Software\Classes\AppUserModelId` (nom et icône). Repli sur le plugin notification
    en cas d'échec.
  - Toast et widget sont synchronisés dans les deux sens : traiter un rappel d'un côté ferme
    le toast et la bannière de l'autre. Vérifié en réel, ainsi que le report depuis le toast et
    la survie d'un rappel reporté à un redémarrage.
  - Limite : les boutons d'un toast resté dans le Centre de notifications n'agissent que si
    l'app tourne (pas d'activateur COM enregistré).
- **Appels rapides** : URIs construites et validées en Rust : `tel:+33…`, Teams
  `msteams:/l/call/0/0?users=4:+33…` (ou une adresse e-mail),
  `whatsapp://send?phone=33…`. WhatsApp n'offre pas d'URI d'appel direct : la conversation
  s'ouvre, l'appel se lance d'un clic. Il n'existe pas d'API publique pour lire les appels du
  téléphone : **aucun appel entrant n'est simulé ni affiché.** Photos des contacts
  redimensionnées en JPEG 96 px dans le widget avant stockage.
- **Système** : `sysinfo` initialisé paresseusement ; batterie via `GetSystemPowerStatus`.
  L'anneau de batterie alerte quand la charge est basse, pas quand elle est pleine.

## Démarrage, instance unique, raccourcis

- **Démarrage avec Windows** : le plugin `autostart` écrit dans `HKLM` (tous les utilisateurs)
  quand le processus est élevé, ce qui a été observé en développement. DeskWidgets utilise
  directement la même bibliothèque (`auto-launch`) en mode `CurrentUser` : entrée `DeskWidgets`
  dans `HKCU\…\Run` avec l'argument `--autostart`. Vérifié : activation et retrait.
- **Instance unique** : relancer DeskWidgets ouvre le gestionnaire de l'instance en cours.
- `Ctrl+Alt+E` (raccourci global) bascule le mode édition.

## Mise à jour automatique (prévue, désactivée)

Le plugin updater n'est pas inclus en v1. Pour l'activer :

1. Générer une paire de clés **hors du dépôt** :
   `npm run tauri signer generate -- -w %USERPROFILE%\.tauri\deskwidgets.key`.
2. Ajouter les secrets GitHub `TAURI_SIGNING_PRIVATE_KEY` (contenu de la clé privée) et
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, puis décommenter ces deux lignes dans
   `.github/workflows/release.yml`.
3. Ajouter `tauri-plugin-updater`, `"bundle": { "createUpdaterArtifacts": true }` et
   `"plugins": { "updater": { "pubkey": "<clé publique>", "endpoints": ["https://github.com/<compte>/<dépôt>/releases/latest/download/latest.json"] } }`.

La clé privée ne doit jamais être commitée. Aucun secret n'est présent dans le dépôt.
