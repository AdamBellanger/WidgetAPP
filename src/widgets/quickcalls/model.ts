import { invoke } from "@tauri-apps/api/core";

export type Method = "tel" | "teams" | "whatsapp";

export interface Contact {
  id: string;
  name: string;
  /** Phone number, or an e-mail address for Teams. */
  target: string;
  method: Method;
  /** Small JPEG data URL (96 px), or null for initials. */
  photo: string | null;
}

export const METHOD_LABEL: Record<Method, string> = {
  tel: "Téléphone",
  teams: "Teams",
  whatsapp: "WhatsApp",
};

const METHODS = new Set<string>(["tel", "teams", "whatsapp"]);

export function isContactList(v: unknown): v is Contact[] {
  return (
    Array.isArray(v) &&
    v.every((c: unknown) => {
      if (typeof c !== "object" || c === null) return false;
      const x = c as Record<string, unknown>;
      return (
        typeof x.id === "string" &&
        typeof x.name === "string" &&
        typeof x.target === "string" &&
        typeof x.method === "string" &&
        METHODS.has(x.method) &&
        (x.photo === null || (typeof x.photo === "string" && x.photo.startsWith("data:image/")))
      );
    })
  );
}

export function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  const first = parts[0]?.[0] ?? "?";
  const last = parts.length > 1 ? (parts[parts.length - 1]?.[0] ?? "") : "";
  return (first + last).toUpperCase();
}

/** Stable pastel hue per name for initials avatars. */
export function hueOf(name: string): number {
  let h = 0;
  for (const ch of name) h = (h * 31 + ch.charCodeAt(0)) % 360;
  return h;
}

/** Rust validates the target and opens tel:, msteams: or whatsapp:. */
export const call = (c: Contact) => invoke<null>("quick_call", { method: c.method, target: c.target });

/** Downscale a picked image to a 96x96 center-cropped JPEG data URL (kept small in the store). */
export async function resizePhoto(file: File, size = 96): Promise<string> {
  const dataUrl = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string") resolve(reader.result);
      else reject(new Error("unexpected reader result"));
    };
    reader.onerror = () => reject(new Error("read failed"));
    reader.readAsDataURL(file);
  });
  const img = await new Promise<HTMLImageElement>((resolve, reject) => {
    const i = new Image();
    i.onload = () => resolve(i);
    i.onerror = () => reject(new Error("decode failed"));
    i.src = dataUrl;
  });
  const side = Math.min(img.naturalWidth, img.naturalHeight);
  const canvas = document.createElement("canvas");
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("no canvas");
  ctx.drawImage(img, (img.naturalWidth - side) / 2, (img.naturalHeight - side) / 2, side, side, 0, 0, size, size);
  return canvas.toDataURL("image/jpeg", 0.85);
}
