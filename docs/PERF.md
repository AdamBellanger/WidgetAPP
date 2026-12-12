# Performances

## Mesure du 12 décembre 2026

| Élément   | Valeur                                                                                                                                                                                                            |
| --------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Build     | `npm run tauri build` (release : LTO, `opt-level = "s"`), v0.1.0                                                                                                                                                  |
| Machine   | AMD Ryzen 9 9955HX (16 cœurs / 32 threads), 31 Go, Windows 11 Pro                                                                                                                                                 |
| Écran     | 2560×1600 à 150 %                                                                                                                                                                                                 |
| WebView2  | 158.0.4370.61                                                                                                                                                                                                     |
| Widgets   | 6 : horloge numérique (sans secondes), calendrier, météo, musique (aucune lecture), système, notes                                                                                                                |
| Situation | Usage normal : widgets derrière une application au premier plan, après environ 40 s de stabilisation                                                                                                              |
| Méthode   | `deskwidgets.exe` et tous ses processus enfants `msedgewebview2.exe`, CPU = temps processeur cumulé sur 60 s / (durée × 32 threads), mémoire = « Plage de travail privée », comme dans le Gestionnaire des tâches |

### Résultats

| Mesure                                 | Valeur                              |
| -------------------------------------- | ----------------------------------- |
| Processus                              | 12 (1 app + 11 WebView2)            |
| CPU moyen, total machine               | **0,16 %** (≈ 5 % d'un seul thread) |
| Mémoire privée totale                  | **251 Mo**                          |
| Plage de travail totale (avec partagé) | 798 Mo                              |
| Processus Rust `deskwidgets.exe`       | 19,7 Mo privés, CPU ≈ 0             |
| Exécutable / installeur NSIS / MSI     | 5,7 Mo / 2,1 Mo / 2,9 Mo            |

Détail par processus (Mo privés) : 73,9 et 36,6 pour les deux plus gros (navigateur et GPU
WebView2, non identifiés plus finement), six processus de rendu de 14 à 21 Mo (un par widget),
plus trois utilitaires de 2 à 7 Mo.

### Lecture

- Le coût est dominé par WebView2 : environ **15 à 20 Mo par widget** et environ 120 Mo
  fixes (navigateur, GPU, utilitaires), partagés par tous les widgets. Le processus Rust
  reste sous 20 Mo.
- Au repos, le CPU vient surtout du widget Système (sondage toutes les 2 s par défaut,
  réglable) ; l'horloge sans secondes ne se redessine qu'une fois par minute (minuteur
  aligné). Avec les secondes, elle ajoute un rendu par seconde, non chiffré ici.
- Widgets masqués (Tout masquer, mode jeu) : les minuteurs JavaScript sont arrêtés
  (`useActive`), il ne reste que les événements. Ce cas n'a pas été chiffré séparément.

## Pistes si la mémoire devient un problème

- Regrouper plusieurs widgets dans une même fenêtre et une même WebView (un rendu partagé),
  au prix d'une gestion de la transparence et des clics plus complexe.
- Suspendre réellement les WebView2 masquées (`ICoreWebView2_3::TrySuspend`), ce que Tauri
  n'expose pas encore.
