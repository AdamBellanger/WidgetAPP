import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "preact/hooks";
import { core } from "../core/api";

interface Props {
  instanceId: string;
  name: string;
}

/** Edit-mode chrome: drag anywhere, resize from the corner, settings/duplicate/delete. */
export function EditOverlay({ instanceId, name }: Props) {
  const [confirmDelete, setConfirmDelete] = useState(false);

  useEffect(() => {
    if (!confirmDelete) return;
    const t = window.setTimeout(() => setConfirmDelete(false), 3000);
    return () => clearTimeout(t);
  }, [confirmDelete]);

  const onDrag = (e: MouseEvent) => {
    if (e.button === 0 && e.target === e.currentTarget) {
      e.preventDefault();
      void getCurrentWindow().startDragging();
    }
  };

  const onResize = (e: MouseEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    void getCurrentWindow().startResizeDragging("SouthEast");
  };

  return (
    <div class="edit-overlay" onMouseDown={onDrag}>
      <div class="edit-toolbar">
        <button class="btn-icon" title="Réglages" onClick={() => void core.openManager("widgets", instanceId)}>
          {""}
        </button>
        <button class="btn-icon" title="Dupliquer" onClick={() => void core.duplicateInstance(instanceId)}>
          {""}
        </button>
        <button
          class="btn-icon danger"
          title={confirmDelete ? "Cliquer encore pour supprimer" : "Supprimer"}
          onClick={() => (confirmDelete ? void core.removeInstance(instanceId) : setConfirmDelete(true))}
        >
          {confirmDelete ? "" : ""}
        </button>
      </div>
      <span class="edit-label">{confirmDelete ? "Confirmer la suppression ?" : name}</span>
      <div class="resize-grip" onMouseDown={onResize} />
    </div>
  );
}
