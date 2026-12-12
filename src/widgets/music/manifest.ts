import { defineWidget } from "../../core/widget";

export default defineWidget({
  id: "music",
  name: "Musique",
  description:
    "Le morceau en cours (Spotify, Apple Music, navigateur…) et, quand rien ne joue, vos derniers albums Apple Music à relancer.",
  icon: "\uE8D6",
  size: { min: { w: 240, h: 100 }, default: { w: 340, h: 160 }, max: { w: 640, h: 320 } },
  settings: {
    artworkBackground: { kind: "toggle", label: "Fond flouté avec la pochette", default: true },
    showSource: { kind: "toggle", label: "Afficher le lecteur utilisé", default: true },
    minimizePlayer: {
      kind: "toggle",
      label: "Réduire Apple Music quand le widget lance la lecture",
      default: true,
    },
  },
});
