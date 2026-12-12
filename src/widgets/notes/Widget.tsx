import { useStored } from "../../core/hooks";
import type { WidgetProps } from "../../core/widget";
import type manifest from "./manifest";
import "./style.css";

const isString = (v: unknown): v is string => typeof v === "string";

export default function Notes({ instanceId, settings }: WidgetProps<typeof manifest.settings>) {
  const [text, setText, loaded] = useStored(instanceId, "notes", "", isString, 600);
  return (
    <div class={`notes font-${settings.font} ${settings.paper ? "paper" : ""}`}>
      {settings.title && <header>{settings.title}</header>}
      <textarea
        value={text}
        disabled={!loaded}
        spellcheck
        placeholder="Écrivez quelque chose…"
        onInput={(e) => setText(e.currentTarget.value)}
        aria-label={settings.title || "Notes"}
      />
    </div>
  );
}
