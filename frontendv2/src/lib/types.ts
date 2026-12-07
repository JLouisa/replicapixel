// TypeScript mirrors of the Rust view models that the Tera dashboard templates
// received through `options.*`. Field names match the serde output exactly.

export type Lang = "en-US" | "es-ES" | "de-DE" | "nl-NL" | "it-IT";

/** sea_orm_active_enums::Status (serialized with its variant name). */
export type Status = "Completed" | "Training" | "Pending" | "Processing" | "Failed" | "Cancelled";

/** sea_orm_active_enums::Account, `rename_all = "lowercase"`. */
export type Account = "website" | "google" | "github";

/** sea_orm_active_enums::ThemePreference, `rename_all = "lowercase"`. */
export type ThemePreference = "light" | "dark" | "system";

export type FeatureStatus = "Suggested" | "Planned" | "InProgress" | "Completed" | "Rejected";

/** views::auth::UserView */
export interface User {
  id: number;
  pid: string;
  name: string;
  email: string;
  account: Account;
}

/** views::auth::UserCreditsView */
export interface UserCredits {
  credit_amount: number;
  model_amount: number;
}

/** views::settings::UserSettingsView */
export interface UserSettings {
  user_id: number;
  enable_notification_email: boolean;
  enable_marketing_email: boolean;
  language: Lang;
  theme: ThemePreference;
}

/** What every dashboard page needed from `options.user`, `options.user_credits`, `options.user_settings`. */
export interface Session {
  user: User;
  credits: UserCredits;
  settings: UserSettings;
}

/** views::training_models::TrainingModelView */
export interface TrainingModel {
  id: number;
  pid: string;
  name: string;
  training_status: Status;
  thumbnail: string | null;
  trigger_word: string;
}

/** views::images::ImageView */
export interface Image {
  pid: string;
  training_model_id: number | null;
  user_prompt: string;
  image_size: string;
  image_s3_key: string;
  image_url_fal: string | null;
  content_type: string;
  image_alt: string;
  /** "Completed" | "Processing" | "Failed" | anything else = still generating */
  image_status: string;
  is_favorite: boolean;
  /** Presigned S3 PUT url, set while the browser still has to copy the fal image to S3. */
  pre_url: string | null;
  /** Presigned S3 GET url for display. Falls back to image_url_fal. */
  s3_pre_url: string | null;
}

/** views::videos::VideoView */
export interface Video {
  pid: string;
  title: string;
  user_prompt: string;
  negative_prompt: string | null;
  alt: string;
  /** Pre-formatted, e.g. "08s". */
  duration: string;
  generate_audio: boolean;
  status: Status;
  aspect_ratio: "widescreen" | "portrait" | "square";
  is_favorite: boolean;
  is_deleted: boolean;
  created_at: string;
  video_url: string | null;
  thumbnail_url: string | null;
  video_pre_url: string | null;
}

/** views::packs::PackView */
export interface Pack {
  id: number;
  pid: string;
  title: string;
  title_url: string;
  short_description: string;
  full_description: string;
  credits: number;
  num_images: number;
  main_image: string;
  used: number;
  is_popular: boolean;
  images: string[] | null;
  features: string[] | null;
}

/** domain::features::FeatureView */
export interface Feature {
  id: number;
  user_id: number;
  title: string;
  description: string;
  status: FeatureStatus;
  created_at: string;
  updated_at: string;
  votes: number;
  is_voted: boolean;
}

/** views::dashboard::TransactionView */
export interface Order {
  id: number;
  pid: string;
  user_id: number;
  plan: string;
  credit_amount: number;
  model_amount: number;
  currency: string;
  status: string;
  /** Pre-formatted by the server: "2025-05-01 13:37 (UTC)". */
  created_at: string;
  /** rust_decimal serializes as a string. */
  payment_amount: string | number;
}

/** Subset of `Website` (website_fields + a few routes) the dashboard needs. */
export interface AppConfig {
  website_name: string;
  /** [serde value, label] pairs, e.g. ["square_hd", "1024x1024 (Square HD)"]. */
  image_sizes: [string, string][];
  /** [value, label] pairs from ImageQuality::to_fields(). */
  quality_models: [string, string][];
  /** Length of every video (the backend's default duration). */
  video_seconds: number;
  /** Credits one video costs: video_seconds x VIDEO_COST_PER_SECOND. */
  video_cost: number;
  create_model: {
    sex: string[];
    ethnicity: string[];
    eye_color: string[];
  };
  policy: {
    privacy: string;
    terms: string;
    model_consent: string;
  };
}

export type Album = "all" | "favorite" | "deleted";

/** Body of POST /api/images/generate (controllers::images::ImageGenRequestParams). */
export interface ImageGenRequest {
  prompt: string;
  training_model_pid: string | null;
  num_inference_steps: number;
  num_images: number;
  image_size: string;
  model: string;
}

/** Body of POST /api/videos/generate (models::videos::VideoGenRequestParams). */
export interface VideoGenRequest {
  name: string;
  prompt: string;
  negative_prompt: string | null;
  aspect_ratio: string;
  enhance_prompt: boolean;
  generate_audio: boolean;
}

/** Body of POST /api/models/upload (models::training_models::TrainingFormParam). */
export interface TrainingModelRequest {
  name: string;
  sex: string;
  age: number;
  eye_color: string;
  bald: boolean;
  ethnicity: string;
  based_on: boolean;
  consent: boolean;
  file_type: "zip";
}

/** Body of POST /api/pack/gen (controllers::packs::PackParams). */
export interface PackGenRequest {
  pack_pid: string;
  model_pid: string | null;
  image_size: string;
}

/** `data` of the ServerResponse returned by POST /api/models/upload. */
export interface PresignedUpload {
  id: string;
  name: string;
  file_type: string;
  pre_url: string;
}

/** A page of a cursor-paginated list. `next_cursor` is the pid to pass as `after`. */
export interface Page<T> {
  items: T[];
  next_cursor: string | null;
}

/** Response of the v2 generate endpoints: the new items plus the new balance. */
export interface Generated<T> {
  items: T[];
  credits: UserCredits;
}

export type SettingToggle = "email" | "marketing" | "dark-mode";
