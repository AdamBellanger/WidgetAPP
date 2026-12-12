import { defineWidget } from "../../core/widget";

export default defineWidget({
  id: "quickcalls",
  name: "Appels rapides",
  description: "Vos favoris en un clic : téléphone, Teams ou WhatsApp.",
  icon: "\uE717",
  size: { min: { w: 200, h: 140 }, default: { w: 320, h: 200 }, max: { w: 700, h: 600 } },
  settings: {
    title: { kind: "text", label: "Titre", default: "Favoris", maxLength: 40 },
    defaultMethod: {
      kind: "select",
      label: "Méthode par défaut des nouveaux contacts",
      default: "tel",
      options: [
        { value: "tel", label: "Téléphone (application par défaut)" },
        { value: "teams", label: "Microsoft Teams" },
        { value: "whatsapp", label: "WhatsApp" },
      ],
    },
  },
});
