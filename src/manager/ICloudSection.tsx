import { useEffect, useState } from "preact/hooks";
import { subscribe } from "../core/api";
import {
  connectICloud,
  disconnectICloud,
  getCalendar,
  syncCalendar,
  syncErrorMessage,
  type CalendarState,
} from "../widgets/calendar/api";

const timeFmt = new Intl.DateTimeFormat("fr-FR", { dateStyle: "short", timeStyle: "short" });

/**
 * iCloud calendar account. Apple has no third-party sign-in for calendars: the user creates an
 * app-specific password; Rust checks it against iCloud and keeps it in the Windows Credential
 * Manager. Nothing secret ever reaches config.json or this webview's storage.
 */
export function ICloudSection() {
  const [state, setState] = useState<CalendarState | null>(null);
  const [appleId, setAppleId] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const off = subscribe("calendar://changed", setState);
    void getCalendar().then(setState);
    return off;
  }, []);

  const connect = (e: Event) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    connectICloud(appleId, password)
      .then((s) => {
        setState(s);
        setPassword("");
      })
      .catch((err: unknown) => setError(syncErrorMessage(typeof err === "string" ? err : "server")))
      .finally(() => setBusy(false));
  };

  if (state?.account) {
    const count = state.events.length;
    return (
      <div class="form">
        <div class="row">
          <span class="row-label">
            Connecté : {state.account}
            <span class="hint">
              {state.syncing
                ? "Synchronisation…"
                : state.error
                  ? syncErrorMessage(state.error)
                  : `${state.calendars.map((c) => c.name).join(", ") || "Aucun calendrier"} · ${count} événement${count > 1 ? "s" : ""}${
                      state.lastSyncMs ? ` · synchronisé le ${timeFmt.format(new Date(state.lastSyncMs))}` : ""
                    }`}
            </span>
          </span>
          <span class="actions">
            <button class="btn" disabled={state.syncing} onClick={() => void syncCalendar()}>
              Synchroniser
            </button>
            <button class="btn danger" onClick={() => void disconnectICloud()}>
              Déconnecter
            </button>
          </span>
        </div>
      </div>
    );
  }

  return (
    <form class="form" onSubmit={connect}>
      <div class="row">
        <span class="row-label">
          Calendrier iCloud
          <span class="hint">
            Lecture seule, synchronisé toutes les 15 minutes. Créez un « mot de passe pour app » sur appleid.apple.com ›
            Connexion et sécurité : votre vrai mot de passe Apple n'est jamais demandé.
          </span>
        </span>
      </div>
      <label class="row">
        <span class="row-label">Identifiant Apple</span>
        <input
          type="email"
          autocomplete="username"
          placeholder="vous@icloud.com"
          value={appleId}
          onInput={(e) => setAppleId(e.currentTarget.value)}
        />
      </label>
      <label class="row">
        <span class="row-label">
          Mot de passe pour app
          <span class="hint">Gardé dans le Gestionnaire d'identification Windows</span>
        </span>
        <input
          type="password"
          autocomplete="off"
          placeholder="xxxx-xxxx-xxxx-xxxx"
          value={password}
          onInput={(e) => setPassword(e.currentTarget.value)}
        />
      </label>
      <div class="row">
        <span class="row-label">{error && <span class="error">{error}</span>}</span>
        <button class="btn primary" type="submit" disabled={busy || !appleId || !password}>
          {busy ? "Connexion…" : "Se connecter"}
        </button>
      </div>
    </form>
  );
}
