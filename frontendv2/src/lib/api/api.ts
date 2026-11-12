// Every call the studio makes to the Rust backend.
//
// Most calls use the JSON API in src/controllers/api_v2.rs (`/api/v2/...`).
// A few reuse endpoints the Tera dashboard already had, where those return
// JSON or nothing (delete/restore image, delete video, settings toggles,
// language, receipt, model upload, logout).
//
// With VITE_USE_MOCKS=true each call is answered by the in-browser mock.
import { links } from "~/lib/links";
import { ApiError, loadMock, request, useMocks } from "./http";
import type {
  Album,
  AppConfig,
  Feature,
  Generated,
  Image,
  ImageGenRequest,
  Lang,
  Order,
  Pack,
  PackGenRequest,
  Page,
  PresignedUpload,
  Session,
  SettingToggle,
  TrainingModel,
  TrainingModelRequest,
  Video,
  VideoGenRequest,
} from "~/lib/types";

// ------------------------------------------------------------------- reads

export async function fetchSession(): Promise<Session> {
  if (useMocks) return (await loadMock()).session();
  return request<Session>("/api/v2/session");
}

export async function fetchConfig(): Promise<AppConfig> {
  if (useMocks) return (await loadMock()).config();
  return request<AppConfig>("/api/v2/config");
}

export async function fetchTrainingModels(): Promise<TrainingModel[]> {
  if (useMocks) return (await loadMock()).models();
  return request<TrainingModel[]>("/api/v2/models");
}

export async function fetchImages(album: Album, after?: string | null): Promise<Page<Image>> {
  if (useMocks) return (await loadMock()).images(album, after ?? undefined);
  const qs = new URLSearchParams({ album });
  if (after) qs.set("after", after);
  return request<Page<Image>>(`/api/v2/images?${qs}`);
}

export async function fetchVideos(after?: string | null): Promise<Page<Video>> {
  if (useMocks) return (await loadMock()).videos(after ?? undefined);
  return request<Page<Video>>(after ? `/api/v2/videos?after=${after}` : "/api/v2/videos");
}

export async function fetchPacks(): Promise<Pack[]> {
  if (useMocks) return (await loadMock()).packs();
  return request<Pack[]>("/api/v2/packs");
}

export async function fetchFeatures(): Promise<Feature[]> {
  if (useMocks) return (await loadMock()).features();
  return request<Feature[]>("/api/v2/features");
}

export async function fetchOrders(): Promise<Order[]> {
  if (useMocks) return (await loadMock()).orders();
  return request<Order[]>("/api/v2/orders");
}

// --------------------------------------------- status polling (one request)

export async function fetchModelStatuses(ids: number[]): Promise<TrainingModel[]> {
  if (useMocks) return (await loadMock()).modelStatuses(ids);
  return request<TrainingModel[]>(`/api/v2/models/status?ids=${ids.join(",")}`);
}

export async function fetchImageStatuses(pids: string[]): Promise<Image[]> {
  if (useMocks) return (await loadMock()).imageStatuses(pids);
  return request<Image[]>(`/api/v2/images/status?pids=${pids.join(",")}`);
}

export async function fetchVideoStatuses(pids: string[]): Promise<Video[]> {
  if (useMocks) return (await loadMock()).videoStatuses(pids);
  return request<Video[]>(`/api/v2/videos/status?pids=${pids.join(",")}`);
}

// --------------------------------------------------------------- images

/** All requested images in one call; the backend sends one fal request per image. */
export async function generateImages(req: ImageGenRequest): Promise<Generated<Image>> {
  if (useMocks) return (await loadMock()).generateImages(req);
  return request<Generated<Image>>("/api/v2/images/generate", { method: "POST", json: req });
}

/** DELETE /api/images/{pid}: soft delete (moves to the Deleted album). */
export async function deleteImage(pid: string): Promise<void> {
  if (useMocks) return (await loadMock()).deleteImage(pid);
  await request(`/api/images/${pid}`, { method: "DELETE", expect: "none" });
}

/** DELETE /api/images/restore/{pid}. */
export async function restoreImage(pid: string): Promise<void> {
  if (useMocks) return (await loadMock()).restoreImage(pid);
  await request(`/api/images/restore/${pid}`, { method: "DELETE", expect: "none" });
}

export async function toggleFavorite(pid: string): Promise<boolean> {
  if (useMocks) return (await loadMock()).toggleFavorite(pid);
  const res = await request<{ is_favorite: boolean }>(`/api/v2/images/${pid}/favorite`, {
    method: "PATCH",
  });
  return res.is_favorite;
}

/** GET /api/images/download/{pid}: presigned S3 url for the original file. */
export async function imageDownloadUrl(pid: string): Promise<string | null> {
  if (useMocks) return null;
  const data = await request<string | { pre_url?: string }>(`/api/images/download/${pid}`);
  return typeof data === "string" ? data : (data.pre_url ?? null);
}

// --------------------------------------------------------------- videos

export async function generateVideo(req: VideoGenRequest): Promise<Generated<Video>> {
  if (useMocks) return (await loadMock()).generateVideo(req);
  return request<Generated<Video>>("/api/v2/videos/generate", { method: "POST", json: req });
}

/** DELETE /api/videos/delete/{pid}: hard delete (S3 objects included). */
export async function deleteVideo(pid: string): Promise<void> {
  if (useMocks) return (await loadMock()).deleteVideo(pid);
  await request(`/api/videos/delete/${pid}`, { method: "DELETE", expect: "none" });
}

// ---------------------------------------------------------------- packs

export async function generatePack(req: PackGenRequest): Promise<Generated<Image>> {
  if (useMocks) return (await loadMock()).generatePack(req);
  return request<Generated<Image>>("/api/v2/packs/generate", { method: "POST", json: req });
}

// ------------------------------------------------------------- features

export async function addFeature(title: string, description: string): Promise<Feature> {
  if (useMocks) return (await loadMock()).addFeature(title, description);
  return request<Feature>("/api/v2/features", { method: "POST", json: { title, description } });
}

/** Toggles the vote and returns the feature with its new count. */
export async function voteFeature(id: number): Promise<Feature> {
  if (useMocks) return (await loadMock()).vote(id);
  return request<Feature>(`/api/v2/features/${id}/vote`, { method: "PATCH" });
}

// ----------------------------------------------------------- billing

/** GET /payment/order/receipt/{order_pid}: Stripe receipt url as plain text. */
export async function receiptUrl(orderPid: string): Promise<string> {
  if (useMocks) return (await loadMock()).receiptUrl();
  return request<string>(`/payment/order/receipt/${orderPid}`, { expect: "text" });
}

// ------------------------------------------------------ settings/account

/**
 * Sets an on/off setting to `value`. The existing endpoint
 * (`PATCH /settings/{kind}/{current}`) stores the opposite of what it is sent,
 * so it is sent `!value`: this sets the value explicitly instead of flipping
 * whatever the server has.
 */
export async function setSetting(kind: SettingToggle, value: boolean): Promise<void> {
  if (useMocks) return (await loadMock()).setSetting(kind, value);
  await request(`/settings/${kind}/${!value}`, { method: "PATCH", expect: "none" });
}

/** Returns an error message, or null on success. */
export async function changePassword(form: {
  current_password: string;
  password: string;
  confirm_password: string;
}): Promise<string | null> {
  if (useMocks) return (await loadMock()).changePassword(form.current_password);
  try {
    await request("/api/v2/auth/password-change", { method: "POST", json: form, expect: "none" });
    return null;
  } catch (err) {
    if (err instanceof ApiError && err.status === 400) return err.message;
    throw err;
  }
}

/** Anonymizes the account and purges its content. `email` must match the account. */
export async function deleteAccount(email: string): Promise<void> {
  if (useMocks) return (await loadMock()).deleteAccount(email);
  await request("/api/v2/account", { method: "DELETE", json: { email }, expect: "none" });
}

/** POST /api/auth/language: saves the preference and sets the `lang` cookie. */
export async function setLanguage(lang: Lang): Promise<void> {
  if (useMocks) {
    document.cookie = `lang=${lang}; path=/; max-age=31536000; samesite=lax`;
    return;
  }
  await request("/api/auth/language", { method: "POST", json: { lang }, expect: "none" });
}

/**
 * GET /api/auth/logout clears the cookie but answers 200 with an htmx
 * `HX-Redirect` header, so a plain link would leave a blank page. Call it,
 * then go to the login page.
 */
export async function logout(): Promise<void> {
  try {
    if (!useMocks) await request("/api/auth/logout", { expect: "none" });
  } finally {
    window.location.assign(links.login());
  }
}

// --------------------------------------------------------- new replica

/** POST /api/models/upload: creates the model row and returns a presigned S3 PUT url for the zip. */
export async function requestModelUpload(form: TrainingModelRequest): Promise<PresignedUpload> {
  if (useMocks) return (await loadMock()).requestModelUpload(form);
  const res = await request<{ status: string; message: string | null; data: PresignedUpload | null }>(
    "/api/models/upload",
    { method: "POST", json: form },
  );
  if (res.status !== "Success" || !res.data) throw new Error(res.message ?? "Upload could not start");
  return res.data;
}

/** PATCH /api/models/upload/completed/{pid}: zip is on S3, start training on fal.ai. */
export async function completeModelUpload(pid: string): Promise<void> {
  if (useMocks) return (await loadMock()).completeModelUpload(pid);
  await request(`/api/models/upload/completed/${pid}`, { method: "PATCH", expect: "none" });
}
