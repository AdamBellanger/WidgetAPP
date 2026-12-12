import { useEffect, useState } from "preact/hooks";
import { subscribe } from "../../core/api";
import { useClock } from "../../core/hooks";
import { formatDuration } from "../../core/time";
import type { WidgetProps } from "../../core/widget";
import { currentPosition, getMedia, mediaControl, sourceName, type MediaState } from "./api";
import type manifest from "./manifest";
import "./style.css";

export default function Music({ settings, active }: WidgetProps<typeof manifest.settings>) {
  const [media, setMedia] = useState<MediaState | null>(null);

  // Event driven: Rust pushes every change; we only fetch once on mount.
  useEffect(() => {
    const off = subscribe("media://changed", setMedia);
    void getMedia().then(setMedia);
    return off;
  }, []);

  // The progress text needs a 1 s tick, but only while something plays and we are visible.
  const now = useClock("second", active && media?.playing === true);

  if (!media?.available) {
    return (
      <div class="music idle">
        <span class="icon note">{"\uE8D6"}</span>
        <span>Aucune lecture en cours</span>
      </div>
    );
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
