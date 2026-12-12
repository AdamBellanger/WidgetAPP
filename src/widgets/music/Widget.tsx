import { useEffect, useState } from "preact/hooks";
import { subscribe } from "../../core/api";
import { useClock } from "../../core/hooks";
import { formatDuration } from "../../core/time";
import type { WidgetProps } from "../../core/widget";
import {
  currentPosition,
  errorText,
  getMedia,
  getRecent,
  mediaControl,
  openAppleMusic,
  playRecent,
  sourceName,
  type MediaState,
  type RecentItem,
} from "./api";
import type manifest from "./manifest";
import "./style.css";

type Settings = WidgetProps<typeof manifest.settings>["settings"];

/** Nothing plays: offer the albums played last in Apple Music, like the macOS widget. */
function Recent({ recent, settings }: { recent: RecentItem[]; settings: Settings }) {
  const [busy, setBusy] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!error) return;
    const t = setTimeout(() => setError(null), 6000);
    return () => clearTimeout(t);
  }, [error]);

  const play = (index: number) => {
    if (busy !== null) return;
    setBusy(index);
    setError(null);
    playRecent(index, settings.minimizePlayer)
      .catch((e: unknown) => setError(errorText(e)))
      .finally(() => setBusy(null));
  };

  const first = recent[0];
  if (!first) {
    return (
      <div class="music idle">
        <span class="icon note">{"\uE8D6"}</span>
        <span>Aucune lecture en cours</span>
        <span class="hint">Vos albums écoutés dans Apple Music apparaîtront ici.</span>
        <button class="btn pill" onClick={() => void openAppleMusic().catch((e: unknown) => setError(errorText(e)))}>
          Ouvrir Apple Music
        </button>
        {error && <span class="error">{error}</span>}
      </div>
    );
  }

  return (
    <div class="music recent">
      {settings.artworkBackground && first.artwork && (
        <img class="backdrop" src={first.artwork} alt="" aria-hidden="true" />
      )}
      <div class="row">
        <button class="artwork big" title={`Écouter ${first.album}`} onClick={() => play(0)}>
          {first.artwork ? <img src={first.artwork} alt={first.album} /> : <span class="icon">{"\uE8D6"}</span>}
        </button>
        <div class="meta">
          <span class="source">Récemment écouté</span>
          <span class="title" title={first.album}>
            {first.album}
          </span>
          <span class="artist" title={first.artist}>
            {first.artist}
          </span>
          <div class="actions">
            <button class="btn pill play-recent" disabled={busy !== null} onClick={() => play(0)}>
              {busy === null ? (
                <>
                  <span class="icon">{"\uE768"}</span> Écouter
                </>
              ) : (
                "Ouverture…"
              )}
            </button>
            {recent.slice(1, 4).map((r, i) => (
              <button
                key={`${r.artist}|${r.album}`}
                class={`tile${busy === i + 1 ? " busy" : ""}`}
                title={`${r.album} — ${r.artist}`}
                disabled={busy !== null}
                onClick={() => play(i + 1)}
              >
                {r.artwork ? <img src={r.artwork} alt={r.album} /> : <span class="icon">{"\uE8D6"}</span>}
              </button>
            ))}
          </div>
        </div>
      </div>
      {error && <span class="error">{error}</span>}
    </div>
  );
}

export default function Music({ settings, active }: WidgetProps<typeof manifest.settings>) {
  const [media, setMedia] = useState<MediaState | null>(null);
  const [recent, setRecent] = useState<RecentItem[]>([]);

  // Event driven: Rust pushes every change; we only fetch once on mount.
  useEffect(() => {
    const offMedia = subscribe("media://changed", setMedia);
    const offRecent = subscribe("media://recent", setRecent);
    void getMedia().then(setMedia);
    void getRecent().then(setRecent);
    return () => {
      offMedia();
      offRecent();
    };
  }, []);

  // The progress text needs a 1 s tick, but only while something plays and we are visible.
  const now = useClock("second", active && media?.playing === true);

  if (!media?.available) {
    return <Recent recent={recent} settings={settings} />;
  }

  const pos = currentPosition(media, now.getTime());
  const progress = media.durationMs > 0 ? (pos / media.durationMs) * 100 : 0;

  return (
    <div class="music">
      {settings.artworkBackground && media.artwork && (
        <img class="backdrop" src={media.artwork} alt="" aria-hidden="true" />
      )}
      <div class="row">
        <div class="artwork">
          {media.artwork ? (
            <img src={media.artwork} alt={media.album || media.title} />
          ) : (
            <span class="icon">{"\uE8D6"}</span>
          )}
        </div>
        <div class="meta">
          {settings.showSource && <span class="source">{sourceName(media.source)}</span>}
          <span class="title" title={media.title}>
            {media.title || "Titre inconnu"}
          </span>
          <span class="artist" title={media.artist}>
            {media.artist}
          </span>
        </div>
      </div>
      {media.durationMs > 0 && (
        <div class="progress">
          <span class="time">{formatDuration(pos)}</span>
          <div
            class="bar"
            role="progressbar"
            aria-valuenow={Math.round(progress)}
            aria-valuemin={0}
            aria-valuemax={100}
          >
            <div class="fill" ref={(el) => el?.style.setProperty("width", `${progress}%`)} />
          </div>
          <span class="time">-{formatDuration(media.durationMs - pos)}</span>
        </div>
      )}
      <div class="controls">
        <button
          class="btn-icon"
          title="Précédent"
          disabled={!media.canPrevious}
          onClick={() => void mediaControl("previous")}
        >
          {"\uE892"}
        </button>
        <button
          class="btn-icon play"
          title={media.playing ? "Pause" : "Lecture"}
          disabled={!media.canPlayPause}
          onClick={() => void mediaControl("toggle")}
        >
          {media.playing ? "\uE769" : "\uE768"}
        </button>
        <button class="btn-icon" title="Suivant" disabled={!media.canNext} onClick={() => void mediaControl("next")}>
          {"\uE893"}
        </button>
      </div>
    </div>
  );
}
