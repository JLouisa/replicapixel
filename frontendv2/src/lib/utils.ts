import { onCleanup } from "solid-js";

/** Calls `onVisible` once when the element scrolls into view (htmx `intersect once`). */
export function observeOnce(el: Element, onVisible: () => void) {
  const observer = new IntersectionObserver((entries) => {
    if (entries.some((e) => e.isIntersecting)) {
      observer.disconnect();
      onVisible();
    }
  });
  observer.observe(el);
  onCleanup(() => observer.disconnect());
}

export function humanFileSize(size: number): string {
  if (size === 0) return "0 B";
  const units = ["B", "kB", "MB", "GB", "TB"];
  const i = Math.floor(Math.log(size) / Math.log(1024));
  return `${(size / Math.pow(1024, i)).toFixed(2)} ${units[i]}`;
}

export const isSameFile = (a: File, b: File) =>
  a.name === b.name && a.size === b.size && a.lastModified === b.lastModified;

/** Longest side of a training photo after downscaling. fal.ai LoRA training works at ~1024px. */
const MAX_TRAINING_SIDE = 2048;

/**
 * Shrinks a photo so its longest side is at most MAX_TRAINING_SIDE, re-encoded
 * as JPEG. Phone photos are often 4000px+ and 5-10 MB each; uploading them at
 * full size only made the zip slow to upload. Smaller photos pass through.
 */
export async function downscalePhoto(file: File): Promise<File> {
  let bitmap: ImageBitmap;
  try {
    bitmap = await createImageBitmap(file);
  } catch {
    return file; // undecodable here; let the backend decide
  }
  const scale = Math.min(1, MAX_TRAINING_SIDE / Math.max(bitmap.width, bitmap.height));
  if (scale === 1) {
    bitmap.close();
    return file;
  }
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(bitmap.width * scale);
  canvas.height = Math.round(bitmap.height * scale);
  canvas.getContext("2d")!.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close();
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/jpeg", 0.92));
  if (!blob) return file;
  const name = file.name.replace(/\.[^.]+$/, "") + ".jpg";
  return new File([blob], name, { type: "image/jpeg", lastModified: file.lastModified });
}

/**
 * Zips the photos. Entries are numbered: the old version keyed entries by file
 * name, so two photos named e.g. "IMG_0001.jpg" silently overwrote each other.
 */
export async function createZip(files: File[], zipName: string): Promise<File> {
  const { zipSync } = await import("fflate");
  const entries: Record<string, Uint8Array> = {};
  for (const [i, file] of files.entries()) {
    entries[`${String(i + 1).padStart(2, "0")}-${file.name}`] = new Uint8Array(await file.arrayBuffer());
  }
  const zipped = zipSync(entries, { level: 0 }); // JPEG/PNG are already compressed
  return new File([zipped as BlobPart], `${zipName}.zip`, { type: "application/zip", lastModified: Date.now() });
}

/** PUT to a presigned S3 url with upload progress (fetch cannot report upload progress). */
export function uploadWithProgress(
  url: string,
  file: Blob,
  contentType: string,
  onProgress: (percent: number) => void,
): Promise<void> {
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open("PUT", url);
    xhr.setRequestHeader("Content-Type", contentType);
    xhr.upload.onprogress = (e) => {
      if (e.lengthComputable) onProgress(Math.round((e.loaded / e.total) * 100));
    };
    xhr.onload = () => (xhr.status >= 200 && xhr.status < 300 ? resolve() : reject(new Error(`S3 upload failed (${xhr.status})`)));
    xhr.onerror = () => reject(new Error("S3 upload failed (network error)"));
    xhr.send(file);
  });
}

/** Starts a browser download for `url`. */
export function downloadFile(url: string, filename: string) {
  const link = document.createElement("a");
  link.href = url;
  link.download = filename || "download";
  document.body.appendChild(link);
  link.click();
  link.remove();
}

/** "My Video!" -> "my-video.mp4" (downloadTitleAdjustment in frontend/lib/utils.ts). */
export const videoFileName = (title: string) =>
  `${title
    .replace(/[^\w\s-]/g, "")
    .trim()
    .replace(/\s+/g, "-")
    .toLowerCase() || "video"}.mp4`;

/** Grow a textarea with its content up to `max` px (autoResize in the Tera forms). */
export function autoResize(el: HTMLTextAreaElement, max = 200) {
  el.style.height = "auto";
  el.style.height = `${Math.min(el.scrollHeight, max)}px`;
}

/** Display url of an image: presigned S3 url, else the fal.ai url while the server copies it. */
export const imageSrc = (img: { s3_pre_url: string | null; image_url_fal: string | null }) =>
  img.s3_pre_url || img.image_url_fal || "";

export const capitalize = (s: string) => (s ? s[0].toUpperCase() + s.slice(1).toLowerCase() : s);
