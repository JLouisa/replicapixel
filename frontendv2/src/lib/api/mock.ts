import type {
  Album,
  AppConfig,
  Feature,
  Image,
  ImageGenRequest,
  Order,
  Pack,
  PackGenRequest,
  PresignedUpload,
  Session,
  SettingToggle,
  TrainingModel,
  TrainingModelRequest,
  Video,
  VideoGenRequest,
} from "~/lib/types";

// In-browser stand-in for the Rust backend (VITE_USE_MOCKS=true). State lives
// until the page reloads. Values mirror what the Rust enums and view models
// serialize to, so switching to the real backend changes nothing.

const uuid = () => crypto.randomUUID();
const now = () => Date.now();
const placeholder = (w: number, h: number, text: string) =>
  `https://placehold.co/${w}x${h}?text=${encodeURIComponent(text)}`;

export const mockConfig: AppConfig = {
  website_name: "ReplicaPixel",
  // ImageSize: serde value + strum Display label.
  image_sizes: [
    ["square", "512x512 (Square)"],
    ["square_hd", "1024x1024 (Square HD)"],
    ["portrait_4_3", "768x1024 (Portrait 4:3)"],
    ["portrait_16_9", "576x1024 (Portrait 16:9)"],
    ["landscape_4_3", "1024x768 (Landscape 4:3)"],
    ["landscape_16_9", "1024x576 (Landscape 16:9)"],
  ],
  // ImageQuality::to_fields()
  quality_models: [
    ["high", "High"],
    ["low", "Low"],
    ["photo", "Photo Realism"],
  ],
  // DurationSeconds::default() and x VIDEO_COST_PER_SECOND
  video_seconds: 8,
  video_cost: 80,
  create_model: {
    sex: ["Male", "Female"],
    ethnicity: [
      "White",
      "Black",
      "Pacific",
      "Hispanic",
      "Asian",
      "South East Asian",
      "South Asian",
      "Middle Eastern",
    ],
    eye_color: ["Brown", "Blue", "Green", "Grey", "Hazel", "Red"],
  },
  policy: {
    privacy: "/policy/privacy",
    terms: "/policy/terms-and-conditions",
    model_consent: "/policy/model-consent",
  },
};

const session: Session = {
  user: { id: 1, pid: uuid(), name: "Demo User", email: "demo@example.com", account: "website" },
  credits: { credit_amount: 120, model_amount: 2 },
  settings: {
    user_id: 1,
    enable_notification_email: true,
    enable_marketing_email: false,
    language: "en-US",
    theme: "dark",
  },
};

let modelSeq = 3;
const models: (TrainingModel & { readyAt?: number })[] = [
  {
    id: 1,
    pid: uuid(),
    name: "anna",
    training_status: "Completed",
    thumbnail: placeholder(288, 320, "Anna"),
    trigger_word: "anna_tok",
  },
  { id: 2, pid: uuid(), name: "marco", training_status: "Completed", thumbnail: null, trigger_word: "marco_tok" },
  { id: 3, pid: uuid(), name: "test run", training_status: "Failed", thumbnail: null, trigger_word: "test_tok" },
];

type MockImage = Image & { deleted: boolean; readyAt?: number; failAt?: number };
const makeImage = (i: number, extra: Partial<MockImage> = {}): MockImage => ({
  pid: uuid(),
  training_model_id: 1,
  user_prompt: `Portrait number ${i}`,
  image_size: "square_hd",
  image_s3_key: `mock/${i}.jpeg`,
  image_url_fal: placeholder(512, 512, `Image ${i}`),
  content_type: "jpeg",
  image_alt: `Generated image ${i}`,
  image_status: "Completed",
  is_favorite: i % 5 === 0,
  pre_url: null,
  s3_pre_url: null,
  deleted: i % 11 === 0,
  ...extra,
});
let images: MockImage[] = Array.from({ length: 48 }, (_, i) =>
  // One failed generation, to show the failed tile.
  makeImage(48 - i, i === 2 ? { image_status: "Failed", image_url_fal: null } : {}),
);

type MockVideo = Video & { readyAt?: number };
let videos: MockVideo[] = [
  {
    pid: uuid(),
    title: "Beach walk",
    user_prompt: "A person walking on the beach at sunset",
    negative_prompt: null,
    alt: "Beach walk",
    duration: "08s",
    generate_audio: true,
    status: "Completed",
    aspect_ratio: "widescreen",
    is_favorite: false,
    is_deleted: false,
    created_at: new Date().toISOString(),
    video_url: "https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4",
    thumbnail_url: placeholder(600, 338, "Beach walk"),
    video_pre_url: null,
  },
  {
    pid: uuid(),
    title: "City timelapse",
    user_prompt: "Timelapse of a city at night",
    negative_prompt: "blur",
    alt: "City timelapse",
    duration: "08s",
    generate_audio: false,
    status: "Failed",
    aspect_ratio: "widescreen",
    is_favorite: false,
    is_deleted: false,
    created_at: new Date().toISOString(),
    video_url: null,
    thumbnail_url: null,
    video_pre_url: null,
  },
];

const packs: Pack[] = [
  ["Corporate Headshots", 40, 20, true],
  ["Summer Vibes", 30, 16, false],
  ["Fantasy Warrior", 50, 24, true],
  ["Black & White Classic", 20, 12, false],
].map(([title, credits, num, popular], i) => ({
  id: i + 1,
  pid: uuid(),
  title: title as string,
  title_url: (title as string).toLowerCase().replace(/\W+/g, "-"),
  short_description: `A ${(title as string).toLowerCase()} photo pack.`,
  full_description: `Generate a full set of ${(title as string).toLowerCase()} photos of your replica, styled and lit by hand-tuned prompts.`,
  credits: credits as number,
  num_images: num as number,
  main_image: placeholder(288, 320, title as string),
  used: 100 + i * 37,
  is_popular: popular as boolean,
  images: Array.from({ length: 5 }, (_, j) => placeholder(400, 400, `${title} ${j + 1}`)),
  features: ["High resolution", "Multiple styles", "Studio lighting", "Ready in minutes"],
}));

let featureSeq = 4;
const features: Feature[] = [
  ["Batch download", "Download a whole album as a zip.", "Planned", 12, true],
  ["Video upscaling", "Upscale generated videos to 4K.", "Suggested", 7, false],
  ["Dark mode", "A dark theme for the studio.", "Completed", 30, false],
  ["Team accounts", "Share credits with teammates.", "InProgress", 4, false],
].map(([title, description, status, votes, is_voted], i) => ({
  id: i + 1,
  user_id: 2,
  title: title as string,
  description: description as string,
  status: status as Feature["status"],
  created_at: new Date().toISOString(),
  updated_at: new Date().toISOString(),
  votes: votes as number,
  is_voted: is_voted as boolean,
}));

const orders: Order[] = [
  ["Completed", "premium", 200, 2, "29.99"],
  ["Pending", "basic", 50, 1, "9.99"],
  ["Failed", "max", 500, 5, "59.99"],
].map(([status, plan, credits, models, amount], i) => ({
  id: 1000 + i,
  pid: uuid(),
  user_id: 1,
  plan: plan as string,
  credit_amount: credits as number,
  model_amount: models as number,
  currency: "usd",
  status: status as string,
  created_at: "2025-05-01 13:37 (UTC)",
  payment_amount: amount as string,
}));

// Pending -> Completed after a delay, like the fal.ai webhook would.
function settleImage(img: MockImage) {
  if (img.readyAt && now() >= img.readyAt) {
    img.image_status = "Completed";
    img.readyAt = undefined;
  }
  // Like the fal.ai error webhook: mark failed and refund the credit.
  if (img.failAt && now() >= img.failAt) {
    img.image_status = "Failed";
    img.image_url_fal = null;
    img.failAt = undefined;
    session.credits.credit_amount += 1;
  }
  return img;
}
function settleVideo(v: MockVideo) {
  if (v.readyAt && now() >= v.readyAt) {
    v.status = "Completed";
    v.video_url = videos.find((x) => x.video_url)?.video_url ?? null;
    v.thumbnail_url = placeholder(600, 338, v.title || "Video");
    v.readyAt = undefined;
  }
  return v;
}
function settleModel(m: TrainingModel & { readyAt?: number }) {
  if (m.readyAt && now() >= m.readyAt) {
    m.training_status = "Completed";
    m.thumbnail = placeholder(288, 320, m.name);
    m.readyAt = undefined;
  }
  return m;
}

const strip = <T extends object>(item: T, ...keys: string[]) => {
  const copy = { ...item } as Record<string, unknown>;
  for (const k of keys) delete copy[k];
  return copy as T;
};

const PAGE = 30;

/** Cursor pagination like /api/v2: newest first, `after` = last pid shown. */
function paginate<T extends { pid: string }>(list: T[], after?: string): { items: T[]; next_cursor: string | null } {
  const start = after ? list.findIndex((x) => x.pid === after) + 1 : 0;
  const slice = list.slice(start, start + PAGE);
  const more = start + PAGE < list.length;
  return { items: slice, next_cursor: more ? (slice[slice.length - 1]?.pid ?? null) : null };
}

const imageOut = (img: MockImage): Image => strip(settleImage(img), "deleted", "readyAt", "failAt");
const videoOut = (v: MockVideo): Video => strip(settleVideo(v), "readyAt");
const modelOut = (m: (typeof models)[number]): TrainingModel => strip(settleModel(m), "readyAt");

export const mock = {
  session: (): Session => structuredClone(session),
  config: (): AppConfig => mockConfig,

  models: () => models.map(modelOut),
  modelStatuses: (ids: number[]) => models.filter((m) => ids.includes(m.id)).map(modelOut),
  requestModelUpload(form: TrainingModelRequest): PresignedUpload {
    const pid = uuid();
    models.unshift({
      id: ++modelSeq,
      pid,
      name: form.name,
      training_status: "Pending",
      thumbnail: null,
      trigger_word: `${form.name}_tok`,
    });
    session.credits.model_amount = Math.max(0, session.credits.model_amount - 1);
    return { id: pid, name: `${form.name}.zip`, file_type: "application/zip", pre_url: "mock://s3" };
  },
  completeModelUpload(pid: string) {
    const m = models.find((x) => x.pid === pid);
    if (m) {
      m.training_status = "Training";
      m.readyAt = now() + 20_000;
    }
  },

  images(album: Album, after?: string) {
    const filtered = images.filter((img) =>
      album === "deleted" ? img.deleted : album === "favorite" ? img.is_favorite && !img.deleted : !img.deleted,
    );
    const page = paginate(filtered, after);
    return { items: page.items.map(imageOut), next_cursor: page.next_cursor };
  },
  imageStatuses: (pids: string[]) => images.filter((i) => pids.includes(i.pid)).map(imageOut),
  /** A prompt containing "fail" simulates a fal.ai failure, refunded like the real webhook. */
  generateImages(req: ImageGenRequest) {
    if (session.credits.credit_amount < req.num_images) throw new Error("Not enough credits");
    session.credits.credit_amount -= req.num_images;
    const fails = /fail/i.test(req.prompt);
    const created = Array.from({ length: req.num_images }, (_, i) =>
      makeImage(images.length + i + 1, {
        user_prompt: req.prompt,
        image_status: "Pending",
        is_favorite: false,
        deleted: false,
        readyAt: fails ? undefined : now() + 4_000 + i * 500,
        failAt: fails ? now() + 3_000 : undefined,
      }),
    );
    images = [...created, ...images];
    return { items: created.map(imageOut), credits: structuredClone(session.credits) };
  },
  deleteImage(pid: string) {
    const img = images.find((x) => x.pid === pid);
    if (img) img.deleted = true;
  },
  restoreImage(pid: string) {
    const img = images.find((x) => x.pid === pid);
    if (img) img.deleted = false;
  },
  toggleFavorite(pid: string) {
    const img = images.find((x) => x.pid === pid);
    if (!img) throw new Error("Image not found");
    img.is_favorite = !img.is_favorite;
    return img.is_favorite;
  },

  videos: (after?: string) => {
    const page = paginate(videos, after);
    return { items: page.items.map(videoOut), next_cursor: page.next_cursor };
  },
  videoStatuses: (pids: string[]) => videos.filter((v) => pids.includes(v.pid)).map(videoOut),
  generateVideo(req: VideoGenRequest) {
    const cost = 8 * 10; // VIDEO_COST_PER_SECOND * duration
    if (session.credits.credit_amount < cost) throw new Error("Not enough credits");
    session.credits.credit_amount -= cost;
    const video: MockVideo = {
      pid: uuid(),
      title: req.name,
      user_prompt: req.prompt,
      negative_prompt: req.negative_prompt,
      alt: req.name,
      duration: "08s",
      generate_audio: req.generate_audio,
      status: "Pending",
      aspect_ratio: req.aspect_ratio as Video["aspect_ratio"],
      is_favorite: false,
      is_deleted: false,
      created_at: new Date().toISOString(),
      video_url: null,
      thumbnail_url: null,
      video_pre_url: null,
      readyAt: now() + 15_000,
    };
    videos = [video, ...videos];
    return { items: [videoOut(video)], credits: structuredClone(session.credits) };
  },
  deleteVideo(pid: string) {
    videos = videos.filter((v) => v.pid !== pid);
  },

  packs: () => packs,
  generatePack(req: PackGenRequest) {
    const pack = packs.find((p) => p.pid === req.pack_pid);
    if (!pack) throw new Error("Pack not found");
    const result = mock.generateImages({
      prompt: pack.title,
      training_model_pid: req.model_pid,
      num_inference_steps: 28,
      num_images: pack.num_images,
      image_size: req.image_size,
      model: "high",
    });
    pack.used += 1;
    return result;
  },

  features: () => structuredClone(features),
  addFeature(title: string, description: string): Feature {
    const feature: Feature = {
      id: ++featureSeq,
      user_id: session.user.id,
      title,
      description,
      status: "Suggested",
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
      votes: 0,
      is_voted: false,
    };
    features.unshift(feature);
    return structuredClone(feature);
  },
  vote(id: number): Feature {
    const f = features.find((x) => x.id === id);
    if (!f) throw new Error("Feature not found");
    f.is_voted = !f.is_voted;
    f.votes += f.is_voted ? 1 : -1;
    return structuredClone(f);
  },

  orders: () => orders,
  receiptUrl: () => "https://dashboard.stripe.com/test/payments",

  setSetting(kind: SettingToggle, value: boolean) {
    if (kind === "email") session.settings.enable_notification_email = value;
    if (kind === "marketing") session.settings.enable_marketing_email = value;
    if (kind === "dark-mode") session.settings.theme = value ? "dark" : "light";
  },
  changePassword(current: string): string | null {
    return current === "wrong" ? "The current password is incorrect" : null;
  },
  deleteAccount(email: string) {
    if (email.trim().toLowerCase() !== session.user.email) {
      throw new Error("The email address does not match this account");
    }
  },
};
