import { query } from "@solidjs/router";
import type { Album } from "~/lib/types";
import * as api from "./api";

// Cached, deduplicated reads. Each one replaces the data a Tera handler used to
// put into `options` before rendering a partial. Revalidate a key after a
// mutation, e.g. `revalidate(getSession.key)` once credits change.

export const getSession = query(() => api.fetchSession(), "session");
export const getConfig = query(() => api.fetchConfig(), "config");
export const getTrainingModels = query(() => api.fetchTrainingModels(), "trainingModels");
/** First page only; later pages are loaded by lib/paged.ts. */
export const getImages = query((album: Album) => api.fetchImages(album), "images");
export const getVideos = query(() => api.fetchVideos(), "videos");
export const getPacks = query(() => api.fetchPacks(), "packs");
export const getFeatures = query(() => api.fetchFeatures(), "features");
export const getOrders = query(() => api.fetchOrders(), "orders");
