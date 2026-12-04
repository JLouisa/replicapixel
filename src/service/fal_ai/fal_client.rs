use super::webhook_auth::{FalWebhookVerifier, WebhookAuthError, FAL_JWKS_URL};
use crate::{
    controllers::webhooks::routes::Webhooks,
    domain::{url::Url, website::WebsiteBasicInfo},
    models::{
        _entities::sea_orm_active_enums::{ImageFormat, ImageSize},
        images::{ImageNew, ImageNewList},
        videos::VideoNew,
        TrainingModelModel, VideoModel,
    },
};
use bytes::Bytes;
use futures::future::join_all;
use loco_rs::app::AppContext;
use rand::Rng;
use reqwest::Client as ReqwestClient;
use reqwest::Error as ReqwestError;
use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};
use serde_json::Error as SerdeError;
use std::path::Path;
use std::time::Duration;
use std::{collections::HashMap, fmt::Debug};
use strum::EnumString;
use strum_macros::Display;
use thiserror::Error;
use tokio_retry::strategy::ExponentialBackoff;
use tokio_retry::RetryIf;

#[derive(Debug, Error)]
pub enum FalAiClientError {
    #[error("Request failed: {0}")]
    RequestFailed(String),
    #[error("Failed to parse JSON: {0}")]
    JsonParse(String),
    #[error("Unexpected error: {0}")]
    Other(String),
    #[error("Unexpected error: {0}")]
    SerdeErr(#[from] SerdeError),
    #[error("Unexpected error: {0}")]
    LocoError(#[from] loco_rs::Error),
    #[error("Unexpected error: {0}")]
    ReqwestErr(#[from] ReqwestError),
    #[error("Fal AI error: {0}")]
    FalApiError(String),
    #[error("fal rejected the request ({status}): {message}")]
    Rejected { status: u16, message: String },
    #[error("Storage error: {0}")]
    StorageError(#[from] loco_rs::storage::StorageError),
}

impl FalAiClientError {
    /// Whether sending the same request again is safe and may work: fal did
    /// not take it (it answered 429 or 5xx, or could not be reached). Not after
    /// a timeout or an unreadable answer: fal may have queued the job already,
    /// and sending it again would pay for it twice.
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Rejected { status, .. } => *status == 429 || *status >= 500,
            Self::ReqwestErr(err) => err.is_connect(),
            _ => false,
        }
    }
}

/// The readable part of a fal error body: the `msg` of each item in a
/// validation error's `detail` list, otherwise the start of the body.
fn fal_error_message(body: &str) -> String {
    let messages: Vec<String> = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|json| json.get("detail")?.as_array().cloned())
        .map(|details| {
            details
                .iter()
                .filter_map(|detail| detail.get("msg")?.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if messages.is_empty() {
        body.chars().take(300).collect()
    } else {
        messages.join("; ")
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct FalAiSettings {
    fal_key: String,
    fal_queue_url: String,
    generate_image_url: String,
    training_model_url: String,
    webhook_url: String,
    /// Where fal publishes the keys its webhooks are signed with.
    #[serde(default = "default_jwks_url")]
    fal_jwks_url: String,
    /// The public address fal sends webhooks to.
    #[serde(default = "default_webhook_base_url")]
    webhook_base_url: String,
}

/// fal's key URL, unless `FAL_WEBHOOK_JWKS_URL` points elsewhere (for tests).
fn default_jwks_url() -> String {
    std::env::var("FAL_WEBHOOK_JWKS_URL").unwrap_or_else(|_| FAL_JWKS_URL.to_string())
}

/// Where fal sends webhooks: the live site, unless `FAL_WEBHOOK_BASE_URL` says
/// otherwise. fal cannot reach localhost, so a local server only gets its
/// webhooks through a public tunnel (cloudflared, ngrok) set here.
fn default_webhook_base_url() -> String {
    std::env::var("FAL_WEBHOOK_BASE_URL").unwrap_or_else(|_| "https://replicapixel.com".into())
}

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// fal's queue answers within seconds; a request is not waited on forever.
const FAL_REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
/// Downloading a finished image or video from fal's storage.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

fn http_client(timeout: Duration) -> ReqwestClient {
    ReqwestClient::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(timeout)
        .build()
        .expect("HTTP client")
}

/// HTTP client for downloading fal's outputs (images, videos): with timeouts,
/// and shared, so connections are reused.
pub fn download_client() -> &'static ReqwestClient {
    static CLIENT: std::sync::OnceLock<ReqwestClient> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| http_client(DOWNLOAD_TIMEOUT))
}

/// The owner/app part of a fal model id, which fal's queue URLs use:
/// `fal-ai/veo3/fast` -> `fal-ai/veo3`.
pub fn queue_app(model_id: &str) -> String {
    model_id
        .splitn(3, '/')
        .take(2)
        .collect::<Vec<_>>()
        .join("/")
}

/// The fal apps this site sends requests to. A webhook's `app` parameter is
/// only used if it is one of these.
pub fn known_queue_apps() -> Vec<String> {
    [
        FalAiImageModel::FluxLora.to_string(),
        FalAiImageModel::FluxLoraInPainting.to_string(),
        FalAiImageModel::JuggernautFluxLora.to_string(),
        FalAiImageModel::PhotoFlux.to_string(),
        FalAiTrainingModel::FluxLoraFastTraining.to_string(),
        FalAiTrainingModel::FluxLoraPortraitTrainer.to_string(),
        FalAiVideoModel::Veo3.to_string(),
    ]
    .iter()
    .map(|model| queue_app(model))
    .collect()
}

/// The URL to submit `model_id` to fal's queue, with fal told to call
/// `webhook_url?app=<owner/app>` when it is done. The app tells the webhook
/// where to fetch the result if fal sends it without one.
fn submit_url(queue_url: &str, webhook_param: &str, webhook_url: &str, model_id: &str) -> String {
    let webhook = format!("{webhook_url}?app={}", queue_app(model_id));
    format!(
        "{queue_url}/{model_id}{webhook_param}{}",
        urlencoding::encode(&webhook)
    )
}

#[derive(Debug, Clone, Deserialize, Serialize, Display)]
#[serde(rename_all = "lowercase")]
enum WebhookType {
    Training,
    Image,
}

#[derive(Debug, Clone, Serialize, PartialEq, Deserialize, strum::EnumString, strum::Display)]
pub enum FalAiVideoModel {
    #[strum(to_string = "fal-ai/veo3/fast")]
    Veo3,
}
impl Default for FalAiVideoModel {
    fn default() -> Self {
        Self::Veo3
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Deserialize, strum::EnumString, strum::Display)]
pub enum FalAiTrainingModel {
    #[strum(to_string = "fal-ai/flux-lora-fast-training")]
    FluxLoraFastTraining,
    #[strum(to_string = "fal-ai/flux-lora-portrait-trainer")]
    FluxLoraPortraitTrainer,
}
impl Default for FalAiTrainingModel {
    fn default() -> Self {
        Self::FluxLoraFastTraining
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Deserialize, strum::EnumString, strum::Display)]
pub enum FalAiImageModel {
    #[strum(to_string = "fal-ai/flux-lora")]
    FluxLora,
    #[strum(to_string = "fal-ai/flux-lora/inpainting")]
    FluxLoraInPainting,
    #[strum(to_string = "rundiffusion-fal/juggernaut-flux-lora")]
    JuggernautFluxLora,
    #[strum(to_string = "rundiffusion-fal/rundiffusion-photo-flux")]
    PhotoFlux,
}
impl Default for FalAiImageModel {
    fn default() -> Self {
        Self::JuggernautFluxLora
    }
}
impl FalAiImageModel {
    pub fn to_fields() -> Vec<(String, String)> {
        vec![
            (String::from("high"), String::from("High")),
            (String::from("low"), String::from("Low")),
            // (String::from("inpainting"), String::from("Inpainting")),
            (String::from("photo"), String::from("Photo Realism")),
        ]
    }
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub enum WebhookPayload {
    Image(FalAiImageModel),
    Training(FalAiTrainingModel),
    Video(FalAiVideoModel),
}
impl Default for WebhookPayload {
    fn default() -> Self {
        Self::Image(FalAiImageModel::default())
    }
}
// 👇 Custom Deserialize implementation
impl<'de> Deserialize<'de> for WebhookPayload {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Ok(WebhookPayload::from_str(&s))
    }
}
impl WebhookPayload {
    pub fn from_str(value: &str) -> Self {
        match value {
            "high" => Self::Image(FalAiImageModel::JuggernautFluxLora),
            "low" => Self::Image(FalAiImageModel::FluxLora),
            // "inpainting" => Self::Image(FalAiImageModel::FluxLoraInPainting),
            "photo" => Self::Image(FalAiImageModel::PhotoFlux),
            "portrait" => Self::Training(FalAiTrainingModel::FluxLoraPortraitTrainer),
            "train-fast" => Self::Training(FalAiTrainingModel::FluxLoraFastTraining),
            _ => Self::default(),
        }
    }

    pub fn webhook_url<'a>(&self, client: &'a FalAiClient) -> &'a str {
        match self {
            Self::Training(FalAiTrainingModel::FluxLoraFastTraining) => {
                &client.flux_lora_fast_training_webhook
            }
            Self::Training(FalAiTrainingModel::FluxLoraPortraitTrainer) => {
                &client.flux_lora_portrait_trainer_webhook
            }
            Self::Image(FalAiImageModel::FluxLora) => &client.flux_lora_webhook,
            Self::Image(FalAiImageModel::PhotoFlux) => &client.photo_flux_webhook,
            Self::Image(FalAiImageModel::JuggernautFluxLora) => {
                &client.juggernaut_flux_lora_webhook
            }
            Self::Image(FalAiImageModel::FluxLoraInPainting) => {
                &client.photo_flux_inpainting_webhook
            }
            Self::Video(FalAiVideoModel::Veo3) => &client.veo3_webhook,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FalAiClient {
    client: ReqwestClient,
    fal_key: String,
    /// fal's queue, e.g. https://queue.fal.run.
    queue_url: String,
    webhook_verifier: FalWebhookVerifier,
    /// False only with `FAL_WEBHOOK_VERIFY=log`: webhooks that fail the
    /// signature check are then accepted and logged, for a first deploy.
    enforce_webhook_signatures: bool,
    pub image_url: String,
    pub training_url: String,
    pub webhook_image: String,
    pub webhook_training: String,
    pub flux_lora_fast_training: String,
    pub flux_lora_portrait_trainer: String,
    pub flux_lora_portrait_trainer_webhook: String,
    pub flux_lora_fast_training_webhook: String,
    pub flux_lora: String,
    pub flux_lora_webhook: String,
    pub juggernaut_flux_lora: String,
    pub juggernaut_flux_lora_webhook: String,
    pub photo_flux: String,
    pub photo_flux_webhook: String,
    pub photo_flux_inpainting: String,
    pub photo_flux_inpainting_webhook: String,
    pub veo3: String,
    pub veo3_webhook: String,
}

impl FalAiClient {
    pub fn new(settings: &FalAiSettings, _website: &WebsiteBasicInfo) -> Self {
        let site = if settings.webhook_base_url.is_empty() {
            default_webhook_base_url()
        } else {
            settings.webhook_base_url.clone()
        };
        let site = site.trim_end_matches('/');
        let fal_site = settings.fal_queue_url.to_owned();
        let image_webhook = format!("{site}{}{}", Webhooks::BASE, Webhooks::API_FAL_AI_IMAGE);
        let training_webhook = format!("{site}{}{}", Webhooks::BASE, Webhooks::API_FAL_AI_TRAINING);
        let video_webhook = format!("{site}{}{}", Webhooks::BASE, Webhooks::API_FAL_AI_VIDEO);
        let submit = |webhook: &str, model_id: String| {
            submit_url(&fal_site, &settings.webhook_url, webhook, &model_id)
        };
        let jwks_url = if settings.fal_jwks_url.is_empty() {
            default_jwks_url()
        } else {
            settings.fal_jwks_url.clone()
        };
        let client = http_client(FAL_REQUEST_TIMEOUT);
        Self {
            webhook_verifier: FalWebhookVerifier::new(client.clone(), jwks_url),
            enforce_webhook_signatures: std::env::var("FAL_WEBHOOK_VERIFY")
                .map_or(true, |mode| mode != "log"),
            queue_url: fal_site.clone(),
            client,
            fal_key: settings.fal_key.to_string(),
            image_url: settings.generate_image_url.to_string(),
            training_url: settings.training_model_url.to_string(),
            webhook_image: format!("{}{image_webhook}", settings.webhook_url),
            webhook_training: format!("{}{training_webhook}", settings.webhook_url),
            flux_lora_fast_training: format!(
                "{}/{}",
                &fal_site,
                FalAiTrainingModel::FluxLoraFastTraining.to_string(),
            ),
            flux_lora_portrait_trainer: format!(
                "{}/{}",
                &fal_site,
                FalAiTrainingModel::FluxLoraPortraitTrainer.to_string(),
            ),
            flux_lora_portrait_trainer_webhook: submit(
                &training_webhook,
                FalAiTrainingModel::FluxLoraPortraitTrainer.to_string(),
            ),
            flux_lora_fast_training_webhook: submit(
                &training_webhook,
                FalAiTrainingModel::FluxLoraFastTraining.to_string(),
            ),
            flux_lora: format!("{}/{}", &fal_site, FalAiImageModel::FluxLora.to_string(),),
            flux_lora_webhook: submit(&image_webhook, FalAiImageModel::FluxLora.to_string()),
            juggernaut_flux_lora: format!(
                "{}/{}",
                &fal_site,
                FalAiImageModel::JuggernautFluxLora.to_string(),
            ),
            juggernaut_flux_lora_webhook: submit(
                &image_webhook,
                FalAiImageModel::JuggernautFluxLora.to_string(),
            ),
            photo_flux: format!("{}/{}", &fal_site, FalAiImageModel::PhotoFlux.to_string(),),
            photo_flux_webhook: submit(&image_webhook, FalAiImageModel::PhotoFlux.to_string()),
            photo_flux_inpainting: format!(
                "{}/{}",
                &fal_site,
                FalAiImageModel::FluxLoraInPainting.to_string(),
            ),
            photo_flux_inpainting_webhook: submit(
                &image_webhook,
                FalAiImageModel::FluxLoraInPainting.to_string(),
            ),
            veo3: format!("{}/{}", &fal_site, FalAiVideoModel::Veo3.to_string(),),
            veo3_webhook: submit(&video_webhook, FalAiVideoModel::Veo3.to_string()),
        }
    }

    pub async fn download_video(
        &self,
        ctx: &AppContext,
        video_model: &VideoModel,
    ) -> Result<Bytes, FalAiClientError> {
        let url = video_model
            .video_url_fal
            .clone()
            .ok_or_else(|| FalAiClientError::RequestFailed("Video url not found".into()))?;
        let video_bytes = self.client.get(&url).send().await?.bytes().await?;
        let str = video_model.storage_key();
        let path = Path::new(&str);
        ctx.storage.upload(&path, &video_bytes).await?;
        Ok(video_bytes)
    }

    pub async fn download_video_mem(
        &self,
        video_model: &VideoModel,
    ) -> Result<Bytes, FalAiClientError> {
        let url = video_model
            .video_url_fal
            .clone()
            .ok_or_else(|| FalAiClientError::RequestFailed("Video url not found".into()))?;
        let video_bytes = self.client.get(&url).send().await?.bytes().await?;
        Ok(video_bytes)
    }

    pub async fn download_video_chunks(
        &self,
        video_model: &VideoModel,
    ) -> Result<Vec<u8>, FalAiClientError> {
        use std::fs;

        let url = video_model
            .video_url_fal
            .clone()
            .ok_or_else(|| FalAiClientError::RequestFailed("Video url not found".into()))?;

        let mut response = self.client.get(&url).send().await?;

        // Check if the request was successful
        if !response.status().is_success() {
            return Err(FalAiClientError::RequestFailed(format!(
                "Download failed with status: {}",
                response.status()
            )));
        }

        // Get the expected content length from the headers
        let content_length = response.content_length().unwrap_or(0);

        // Pre-allocate a buffer for efficiency, if possible
        let mut received_bytes: Vec<u8> = Vec::with_capacity(content_length as usize);

        // Stream the response body chunk by chunk
        while let Some(chunk) = response.chunk().await? {
            received_bytes.extend_from_slice(&chunk);
        }

        fs::write("storage/videos/webhook_video.mp4", &received_bytes)
            .expect("Failed to write debug video");
        tracing::info!("Successfully wrote buffer to /tmp/webhook_video.mp4");

        Ok(received_bytes)
    }

    pub async fn send_queue_webhook_with_retries<V, R>(
        &self,
        body: &V,
        retries: usize,
    ) -> Result<R, FalAiClientError>
    where
        V: FluxExt + Serialize + Debug,
        R: DeserializeOwned,
    {
        let base_strategy = ExponentialBackoff::from_millis(300)
            .factor(2)
            .max_delay(Duration::from_secs(3))
            .take(retries);

        // Apply jitter to each delay in the strategy
        let jittered_strategy = base_strategy.map(|delay| {
            let jitter_factor = rand::rng().random_range(0.8..1.2); // ±20% jitter
            let jittered_millis = (delay.as_millis() as f64 * jitter_factor) as u64;
            Duration::from_millis(jittered_millis)
        });

        // Only failures where fal certainly did not take the job are retried:
        // sending again after a timeout could start (and bill) a second job.
        let fal_response = RetryIf::spawn(
            jittered_strategy,
            || async {
                self.send_queue_webhook_all::<V, R>(body)
                    .await
                    .inspect_err(|err| tracing::warn!(error = %err, "fal request failed"))
            },
            FalAiClientError::is_retryable,
        )
        .await?;

        Ok(fal_response)
    }

    /// Sends an image generation request via a webhook to the Flux Lora API.
    ///
    /// This function posts a serialized request body (`V`) to the configured Flux Lora webhook
    /// endpoint and attempts to deserialize the response into type `R`.
    ///
    /// # Type Parameters
    /// - `V`: The request type. Must implement `FluxExt` and be serializable with `serde::Serialize`.
    /// - `R`: The expected response type. Must implement `serde::de::DeserializeOwned`.
    ///
    /// # Arguments
    /// - `body`: A reference to the request payload.
    ///
    /// # Returns
    /// - `Ok(R)`: If the request succeeds and the response is deserialized.
    /// - `Err(FalAiClientError)`: If any part of the request or response handling fails.
    pub async fn send_queue_webhook_all<V, R>(&self, body: &V) -> Result<R, FalAiClientError>
    where
        V: FluxExt + Serialize + Debug,
        R: DeserializeOwned,
    {
        let response = self
            .client
            .post(body.model().webhook_url(self))
            .header("Authorization", format!("Key {}", &self.fal_key))
            .json(body)
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            let message = fal_error_message(&response.text().await.unwrap_or_default());
            return Err(FalAiClientError::Rejected {
                status: status.as_u16(),
                message,
            });
        }
        Ok(response.json::<R>().await?)
    }

    /// Sends every image to fal at once; the ones fal does not accept are sent
    /// one more time. Returns the accepted images, each with its fal request id.
    pub async fn send_images(&self, images: &ImageNewList) -> ImageNewList {
        let (mut accepted, retry) = self.send_images_once(images.as_ref()).await;
        if !retry.is_empty() {
            let (accepted_on_retry, _) = self.send_images_once(&retry).await;
            accepted.extend(accepted_on_retry);
        }
        ImageNewList::new(accepted)
    }

    /// Sends each image once. Returns the accepted images, each with its fal
    /// request id, and the ones worth sending again (see
    /// [`FalAiClientError::is_retryable`]).
    async fn send_images_once(&self, images: &[ImageNew]) -> (Vec<ImageNew>, Vec<ImageNew>) {
        let requests = images.iter().map(|image| async move {
            let body = FluxLoraImageGenerate::from(image.clone());
            let sent = self
                .send_queue_webhook_all::<FluxLoraImageGenerate, QueueResponse>(&body)
                .await;
            (image, sent)
        });
        let mut accepted = Vec::new();
        let mut retry = Vec::new();
        for (image, sent) in join_all(requests).await {
            match sent {
                Ok(queued) => accepted.push(ImageNew {
                    fal_ai_request_id: Some(queued.request_id),
                    ..image.clone()
                }),
                Err(err) => {
                    tracing::error!(image = %image.pid, error = %err, "fal did not accept the image");
                    if err.is_retryable() {
                        retry.push(image.clone());
                    }
                }
            }
        }
        (accepted, retry)
    }

    /// Fetches the output of a finished request. `app` is the owner/app part
    /// of the model id (see [`queue_app`]): fal's result URLs use only that.
    pub async fn request_result<T: DeserializeOwned>(
        &self,
        app: &str,
        request_id: &str,
    ) -> Result<T, FalAiClientError> {
        let url = format!("{}/{app}/requests/{request_id}", self.queue_url);
        let response = self
            .client
            .get(&url)
            .header("Authorization", format!("Key {}", &self.fal_key))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(FalAiClientError::FalApiError(format!(
                "fetching the result of {request_id} returned {}",
                response.status()
            )));
        }
        Ok(response.json::<T>().await?)
    }

    /// Accepts a webhook only if fal signed exactly these headers and body.
    pub async fn verify_webhook(
        &self,
        headers: &axum::http::HeaderMap,
        body: &[u8],
    ) -> Result<(), WebhookAuthError> {
        self.webhook_verifier.verify(headers, body).await
    }

    /// Whether a webhook that fails the signature check is refused. Always,
    /// unless `FAL_WEBHOOK_VERIFY=log` is set.
    pub fn enforces_webhook_signatures(&self) -> bool {
        self.enforce_webhook_signatures
    }

    pub async fn request_cancel(&self, request_id: &str) -> Result<(), FalAiClientError> {
        let response = self
            .client
            .put(format!(
                "{}/requests/{}/cancel",
                &self.image_url, request_id
            ))
            .header("Authorization", format!("Key {}", &self.fal_key))
            .send()
            .await
            .map_err(|_| {
                loco_rs::Error::Message("Error processing Cancel Request: 104".to_string())
            })?;

        println!("Response: {:?}", response);

        Ok(())
    }
}

// ========================
// Enums
// ========================

/// Represents the status of a response.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum StatusResponse {
    Ok,
    Error,
}

#[derive(Serialize, Deserialize, Debug)]
pub enum FluxStatus {
    #[serde(rename = "IN_QUEUE")]
    InQueue,
    #[serde(rename = "IN_PROGRESS")]
    InProgress,
    #[serde(rename = "COMPLETED")]
    Completed,
}

impl Default for FluxStatus {
    fn default() -> Self {
        Self::InProgress
    }
}

/// Represents the size of an image.
// #[derive(Debug, Clone, Copy, EnumString, Serialize, Deserialize, EnumIter, PartialEq, Eq)]

// ========================
// Structs: Image and Payloads
// ========================

/// Represents an image with metadata.
#[derive(Serialize, Deserialize, Debug)]
pub struct FileInfo {
    pub url: String,
    pub content_type: Option<String>,
    pub file_name: Option<String>,
    pub file_size: Option<u64>,
    pub file_data: Option<String>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct SuccessfulPayloadTraining {
    pub diffusers_lora_file: FileInfo,
    pub config_file: FileInfo,
    pub debug_preprocessed_output: Option<FileInfo>,
}
impl SuccessfulPayloadTraining {
    pub fn lora(&self) -> String {
        self.diffusers_lora_file.url.to_owned()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Image {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub content_type: Option<String>,
}

/// Represents a successful response payload containing images and a seed.
#[derive(Debug, Serialize, Deserialize)]
pub struct SuccessfulPayload {
    pub images: Vec<Image>,
    pub prompt: String,
    pub seed: u64,
    pub timings: Option<serde_json::Value>,
    pub has_nsfw_concepts: Option<Vec<bool>>,
}
impl SuccessfulPayload {
    pub fn image_url(&self) -> Option<String> {
        self.images
            .first()
            .map(|first_image| first_image.url.clone())
    }
}

/// Represents details of an error.
#[derive(Debug, Serialize, Deserialize)]
pub struct ErrorDetail {
    loc: Vec<String>,
    msg: String,
    r#type: String,
}

/// Represents an error response payload containing error details.
#[derive(Debug, Serialize, Deserialize)]
pub struct ErrorPayload {
    detail: Vec<ErrorDetail>,
}

// ========================
// Struct: Webhook Response
// ========================

/// Represents the response from the Flux API webhook.
#[derive(Debug, Serialize, Deserialize)]
pub struct FluxApiWebhookResponse {
    pub request_id: String,
    pub gateway_request_id: String,
    pub status: StatusResponse,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload_error: Option<String>,
}

impl FluxApiWebhookResponse {
    /// Extracts a successful payload from the response.
    pub fn successful_img_opt(&self) -> Option<String> {
        let value = self.payload.clone()?;
        let new_value: SuccessfulPayload = serde_json::from_value(value).ok()?;
        new_value
            .images
            .first()
            .map(|first_image| first_image.url.clone())
    }
    pub fn successful_training_opt(&self) -> Option<String> {
        let value = self.payload.clone()?;
        let payload: SuccessfulPayloadTraining = serde_json::from_value(value).ok()?;
        Some(payload.lora())
    }
    pub fn successful_video_opt(&self) -> Option<String> {
        let value = self.payload.clone()?;
        let payload: SuccessFalVideoPayload = serde_json::from_value(value).ok()?;
        Some(payload.video_url())
    }
    /// Extracts an error payload from the response.
    pub fn error(&self) -> ErrorPayload {
        let payload: ErrorPayload = serde_json::from_value(self.payload.clone().unwrap()).unwrap();
        payload
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub struct FluxResponse {
    pub request_id: String,
    pub gateway_request_id: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct FluxStatusResponse {
    status: FluxStatus,
    queue_position: i32,
    response_url: String,
}

//? Working ================================

/// fal's answer to a queue submission. Only `request_id` is required: a 2xx
/// answer means fal took the job, so it must not fail on a field fal leaves
/// out or changes (that would refund a job fal is running).
#[derive(Debug, Serialize, Deserialize, Default)]
pub struct QueueResponse {
    pub request_id: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub response_url: String,
    #[serde(default)]
    pub status_url: String,
    #[serde(default)]
    pub cancel_url: String,
    #[serde(default)]
    pub logs: Option<serde_json::Value>,
    #[serde(default)]
    pub metrics: HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub queue_position: usize,
}
impl QueueResponse {
    pub fn test() -> QueueResponse {
        Self {
            request_id: uuid::Uuid::new_v4().to_string(),
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Lora {
    pub path: String,
    pub scale: f32,
}

#[derive(Serialize, Debug)]
pub struct UltraFineTuned {
    pub prompt: String,
    pub num_images: u8,
    pub image_size: ImageSize,
    pub steps: u16,
    pub guidance_scale: f32,
    pub enable_safety_checker: bool,
    pub safety_tolerance: i32,
    pub output_format: ImageFormat,
    pub aspect_ratio: String,
    pub finetune_strength: f32,
    pub finetune_id: Lora,
}

/// Represents a request to generate images using Flux Lora.
#[derive(Serialize, Debug)]
pub struct FluxLoraImageGenerate {
    pub prompt: String,
    pub image_size: ImageSize,
    /// fal's name for it; fal ignored the "steps" sent before, so every image
    /// used its default of 28.
    pub num_inference_steps: u16,
    pub guidance_scale: f32,
    pub num_images: u8,
    pub enable_safety_checker: bool,
    pub output_format: ImageFormat,
    pub loras: Vec<Lora>,
    pub photo_lora_scale: f32,
    #[serde(skip_serializing)]
    pub model: WebhookPayload,
}
impl From<ImageNew> for FluxLoraImageGenerate {
    fn from(value: ImageNew) -> Self {
        Self {
            prompt: value.sys_prompt.into_inner(),
            image_size: value.image_size,
            num_inference_steps: value.num_inference_steps as u16,
            loras: value.loras,
            model: value.model,
            ..Default::default()
        }
    }
}
impl Default for FluxLoraImageGenerate {
    fn default() -> Self {
        Self {
            prompt: "".to_string(),
            image_size: ImageSize::default(),
            num_inference_steps: 28,
            guidance_scale: 3.5,
            num_images: 1,
            enable_safety_checker: false,
            output_format: ImageFormat::default(),
            photo_lora_scale: 1.0,
            loras: vec![],
            model: WebhookPayload::Image(FalAiImageModel::default()),
        }
    }
}

/// Represents the schema for training a Lora model.
#[derive(Serialize, Deserialize, Debug)]
pub struct FluxLoraTrainingSchema {
    pub images_data_url: String,
    pub trigger_word: String,
    pub steps: i32,
    pub create_mask: bool,
    pub is_style: bool,
    #[serde(skip_serializing)]
    pub model: WebhookPayload,
}
impl FluxLoraTrainingSchema {
    pub fn from_training(value: &TrainingModelModel, images_data_url: Url) -> Self {
        Self {
            images_data_url: images_data_url.into_inner(),
            trigger_word: value.trigger_word.clone(),
            steps: value.steps.clone(),
            create_mask: value.create_mask.clone(),
            is_style: value.is_style.clone(),
            model: WebhookPayload::Training(FalAiTrainingModel::default()),
        }
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub struct FluxQueueResponse {
    pub request_id: String,
    pub response_url: String,
    pub status_url: String,
    pub cancel_url: String,
}

pub trait FluxExt {
    fn model(&self) -> WebhookPayload;
}
impl FluxExt for FluxLoraImageGenerate {
    fn model(&self) -> WebhookPayload {
        self.model.clone()
    }
}
impl FluxExt for FluxLoraTrainingSchema {
    fn model(&self) -> WebhookPayload {
        self.model.clone()
    }
}
impl FluxExt for FalVideoSend {
    fn model(&self) -> WebhookPayload {
        self.model.clone()
    }
}

// ==================================================

#[derive(Serialize, Debug)]
pub struct FalVideoSend {
    pub prompt: String,
    pub negative_prompt: Option<String>,
    pub aspect_ratio: String,
    pub duration: String,
    pub enhance_prompt: bool,
    pub seed: Option<i32>,
    pub generate_audio: bool,
    #[serde(skip_serializing)]
    pub model: WebhookPayload,
}
impl From<VideoNew> for FalVideoSend {
    fn from(value: VideoNew) -> Self {
        Self {
            prompt: value.sys_prompt.into_inner(),
            negative_prompt: value.negative_prompt.into_inner(),
            aspect_ratio: value.aspect_ratio.to_fal_api(),
            duration: value.duration.to_fal_api(),
            enhance_prompt: value.enhance_prompt,
            seed: value.seed,
            generate_audio: value.generate_audio,
            model: value.model,
        }
    }
}

#[derive(Deserialize, Debug)]
pub struct SuccessFalVideoPayload {
    pub video: VideoUrl,
}
impl SuccessFalVideoPayload {
    pub fn video_url(&self) -> String {
        self.video.url.to_owned()
    }
}

#[derive(Deserialize, Debug)]
pub struct VideoUrl {
    pub url: String,
}

/// Video lengths Veo3 accepts: 4, 6 or 8 seconds.
#[derive(Serialize, Debug, Clone, Deserialize, EnumString)]
pub enum DurationSeconds {
    #[serde(rename = "04s")]
    #[strum(to_string = "04")]
    Four,
    #[serde(rename = "06s")]
    #[strum(to_string = "06")]
    Six,
    #[serde(rename = "08s")]
    #[strum(to_string = "08")]
    Eight,
}
impl DurationSeconds {
    pub fn to_fal_api(&self) -> String {
        format!("{}s", self.to_int())
    }
    pub fn to_int(&self) -> i32 {
        match self {
            DurationSeconds::Four => 4,
            DurationSeconds::Six => 6,
            DurationSeconds::Eight => 8,
        }
    }
}
impl Default for DurationSeconds {
    fn default() -> Self {
        Self::Eight
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::images::SysPrompt;
    use axum::response::IntoResponse;
    use std::collections::HashSet;
    use std::sync::{Arc, Mutex};

    /// A fal stand-in that rejects each prompt in `rejections` that many times
    /// (500), then accepts it, and finds prompts starting with "invalid"
    /// invalid (422). Accepting, it sends only the request id and status.
    /// Returns its URL and every prompt it received.
    async fn fake_fal(
        rejections: HashMap<&'static str, usize>,
    ) -> (String, Arc<Mutex<Vec<String>>>) {
        let received = Arc::new(Mutex::new(Vec::new()));
        let rejections = Arc::new(Mutex::new(rejections));
        let log = received.clone();
        let app =
            axum::Router::new().fallback(move |axum::Json(body): axum::Json<serde_json::Value>| {
                let (rejections, log) = (rejections.clone(), log.clone());
                async move {
                    let prompt = body["prompt"].as_str().unwrap_or_default().to_string();
                    log.lock().unwrap().push(prompt.clone());
                    if prompt.starts_with("invalid") {
                        let detail = serde_json::json!({ "detail": [
                            { "loc": ["body", "aspect_ratio"], "msg": "Input should be '16:9' or '9:16'", "type": "literal_error" }
                        ]});
                        return (axum::http::StatusCode::UNPROCESSABLE_ENTITY, axum::Json(detail))
                            .into_response();
                    }
                    if let Some(left) = rejections.lock().unwrap().get_mut(prompt.as_str()) {
                        if *left > 0 {
                            *left -= 1;
                            return axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response();
                        }
                    }
                    axum::Json(serde_json::json!({
                        "status": "IN_QUEUE", "request_id": format!("req-{prompt}")
                    }))
                    .into_response()
                }
            });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (url, received)
    }

    fn client(queue_url: &str) -> FalAiClient {
        let settings = FalAiSettings {
            fal_key: "test".into(),
            fal_queue_url: queue_url.into(),
            generate_image_url: String::new(),
            training_model_url: String::new(),
            webhook_url: "?fal_webhook=".into(),
            fal_jwks_url: "http://unused".into(),
            webhook_base_url: "https://tunnel.example/".into(),
        };
        FalAiClient::new(&settings, &WebsiteBasicInfo::default())
    }

    fn video(prompt: &str) -> FalVideoSend {
        FalVideoSend {
            prompt: prompt.into(),
            negative_prompt: None,
            aspect_ratio: "16:9".into(),
            duration: DurationSeconds::default().to_fal_api(),
            enhance_prompt: false,
            seed: None,
            generate_audio: false,
            model: WebhookPayload::Video(FalAiVideoModel::Veo3),
        }
    }

    #[tokio::test]
    async fn does_not_resend_an_image_fal_found_invalid() {
        let (url, received) = fake_fal(HashMap::new()).await;
        let mut images = images(2);
        images = ImageNewList::new(
            images
                .into_inner()
                .into_iter()
                .zip(["p0", "invalid1"])
                .map(|(image, prompt)| ImageNew {
                    sys_prompt: SysPrompt::new(prompt),
                    ..image
                })
                .collect(),
        );

        let accepted = client(&url).send_images(&images).await;

        assert_eq!(accepted.as_ref().len(), 1);
        assert_eq!(
            sorted(&received),
            ["invalid1", "p0"],
            "a 422 is not sent again"
        );
    }

    #[tokio::test]
    async fn video_requests_are_retried_only_when_fal_did_not_take_them() {
        let (url, received) = fake_fal(HashMap::from([("busy", 2)])).await;
        let client = client(&url);

        let invalid = client
            .send_queue_webhook_with_retries::<_, QueueResponse>(&video("invalid video"), 3)
            .await;
        let busy = client
            .send_queue_webhook_with_retries::<_, QueueResponse>(&video("busy"), 3)
            .await;

        match invalid {
            Err(FalAiClientError::Rejected { status, message }) => {
                assert_eq!(status, 422);
                assert_eq!(message, "Input should be '16:9' or '9:16'");
            }
            other => panic!("expected a rejection, got {other:?}"),
        }
        assert_eq!(busy.unwrap().request_id, "req-busy");
        let count = |prompt: &str| {
            received
                .lock()
                .unwrap()
                .iter()
                .filter(|p| *p == prompt)
                .count()
        };
        assert_eq!(count("invalid video"), 1, "a 422 is not retried");
        assert_eq!(count("busy"), 3, "two 500s, then accepted");
    }

    #[test]
    fn only_failures_fal_did_not_take_are_retryable() {
        let rejected = |status| FalAiClientError::Rejected {
            status,
            message: String::new(),
        };
        assert!(rejected(429).is_retryable());
        assert!(rejected(503).is_retryable());
        assert!(!rejected(422).is_retryable());
        assert!(!FalAiClientError::FalApiError("unreadable answer".into()).is_retryable());
        assert_eq!(
            fal_error_message("upstream timed out"),
            "upstream timed out"
        );
    }

    #[test]
    fn request_bodies_use_fal_field_names() {
        let image = serde_json::to_value(FluxLoraImageGenerate {
            num_inference_steps: 50,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(image["num_inference_steps"], 50);
        assert!(image.get("steps").is_none());
        assert!(image.get("model").is_none());

        let video = serde_json::to_value(video("p")).unwrap();
        assert!(
            video.get("model").is_none(),
            "internal field not sent to fal"
        );
        assert_eq!(video["duration"], "8s");
    }

    #[test]
    fn webhooks_go_to_the_configured_base_url() {
        let client = client("https://queue.fal.run");
        assert_eq!(
            client.veo3_webhook,
            "https://queue.fal.run/fal-ai/veo3/fast?fal_webhook=\
             https%3A%2F%2Ftunnel.example%2Fapi%2Fwebhooks%2Ffal-ai%2Fvideo%3Fapp%3Dfal-ai%2Fveo3"
        );
    }

    #[test]
    fn queue_urls_use_only_the_owner_and_app() {
        assert_eq!(queue_app("fal-ai/veo3/fast"), "fal-ai/veo3");
        assert_eq!(queue_app("fal-ai/flux-lora/inpainting"), "fal-ai/flux-lora");
        assert_eq!(
            queue_app("rundiffusion-fal/juggernaut-flux-lora"),
            "rundiffusion-fal/juggernaut-flux-lora"
        );
        let apps = known_queue_apps();
        assert!(apps.contains(&"fal-ai/flux-lora-fast-training".to_string()));
        assert!(apps.contains(&"fal-ai/veo3".to_string()));
    }

    #[test]
    fn submit_url_tells_fal_which_app_to_report() {
        let url = submit_url(
            "https://queue.fal.run",
            "?fal_webhook=",
            "https://replicapixel.com/api/webhooks/fal-ai/video",
            "fal-ai/veo3/fast",
        );
        assert_eq!(
            url,
            "https://queue.fal.run/fal-ai/veo3/fast?fal_webhook=\
             https%3A%2F%2Freplicapixel.com%2Fapi%2Fwebhooks%2Ffal-ai%2Fvideo%3Fapp%3Dfal-ai%2Fveo3"
        );
    }

    fn images(count: usize) -> ImageNewList {
        ImageNewList::new(
            (0..count)
                .map(|i| ImageNew {
                    pid: uuid::Uuid::new_v4(),
                    sys_prompt: SysPrompt::new(format!("p{i}")),
                    ..Default::default()
                })
                .collect(),
        )
    }

    fn sorted(received: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
        let mut prompts = received.lock().unwrap().clone();
        prompts.sort();
        prompts
    }

    #[tokio::test]
    async fn resends_only_the_images_fal_rejected() {
        let (url, received) = fake_fal(HashMap::from([("p1", 1), ("p3", 1)])).await;
        let images = images(4);

        let accepted = client(&url).send_images(&images).await;

        let pids =
            |list: &ImageNewList| list.as_ref().iter().map(|i| i.pid).collect::<HashSet<_>>();
        assert_eq!(accepted.as_ref().len(), 4, "each image exactly once");
        assert_eq!(pids(&accepted), pids(&images));
        assert!(accepted
            .as_ref()
            .iter()
            .all(|i| i.fal_ai_request_id.is_some()));
        // Four first tries plus one retry each for p1 and p3. The old retry sent
        // every image again (eight requests) and returned duplicates.
        assert_eq!(sorted(&received), ["p0", "p1", "p1", "p2", "p3", "p3"]);
    }

    #[tokio::test]
    async fn leaves_out_images_rejected_twice() {
        let (url, received) = fake_fal(HashMap::from([("p0", 2)])).await;

        let accepted = client(&url).send_images(&images(2)).await;

        assert_eq!(accepted.as_ref().len(), 1);
        assert_eq!(accepted.as_ref()[0].sys_prompt.as_ref(), "p1");
        assert_eq!(sorted(&received), ["p0", "p0", "p1"]);
    }
}
