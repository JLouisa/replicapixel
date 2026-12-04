//! fal.ai: the models this site uses, the requests it sends them, and the
//! webhooks fal sends back.
//!
//! Requests go through fal's queue: [`FalAiClient::submit`] posts a request to
//! `<queue>/<model id>` together with the webhook fal calls when it is done
//! (see `controllers::webhooks`). That webhook URL names the model's queue app,
//! so a result fal sends without a payload can still be fetched
//! ([`FalAiClient::request_result`]). A request whose webhook never came is
//! looked up with [`FalAiClient::request_status`] (see `tasks::settle_stuck`).

use super::webhook_auth::{FalWebhookVerifier, WebhookAuthError};
use crate::{
    controllers::webhooks::routes::Webhooks,
    domain::url::Url,
    models::{
        _entities::sea_orm_active_enums::{ImageFormat, ImageSize},
        images::{ImageNew, ImageNewList},
        videos::VideoNew,
        TrainingModelModel,
    },
};
use futures::future::join_all;
use rand::Rng;
use reqwest::Client as ReqwestClient;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{collections::HashMap, time::Duration};
use strum::EnumString;
use thiserror::Error;
use tokio_retry::{strategy::ExponentialBackoff, RetryIf};

// ------------------------------------------------------------------ errors

#[derive(Debug, Error)]
pub enum FalAiClientError {
    #[error("Request failed: {0}")]
    RequestFailed(String),
    #[error("Request to fal failed: {0}")]
    ReqwestErr(#[from] reqwest::Error),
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

    /// Whether fal could not answer a question about a request right now
    /// (429, 5xx, a network error or timeout), so asking again later may
    /// work. Any other rejection is fal's answer.
    pub fn is_temporary(&self) -> bool {
        match self {
            Self::Rejected { status, .. } => *status == 429 || *status >= 500,
            Self::ReqwestErr(_) | Self::RequestFailed(_) | Self::StorageError(_) => true,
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

// ------------------------------------------------------------------ models

/// A fal model this site sends requests to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FalModel {
    FluxLora,
    FluxLoraInpainting,
    #[default]
    JuggernautFluxLora,
    PhotoFlux,
    FluxLoraFastTraining,
    FluxLoraPortraitTrainer,
    Veo3Fast,
}

impl FalModel {
    pub const ALL: [FalModel; 7] = [
        Self::FluxLora,
        Self::FluxLoraInpainting,
        Self::JuggernautFluxLora,
        Self::PhotoFlux,
        Self::FluxLoraFastTraining,
        Self::FluxLoraPortraitTrainer,
        Self::Veo3Fast,
    ];

    /// fal's id for the model.
    pub fn id(self) -> &'static str {
        match self {
            Self::FluxLora => "fal-ai/flux-lora",
            Self::FluxLoraInpainting => "fal-ai/flux-lora/inpainting",
            Self::JuggernautFluxLora => "rundiffusion-fal/juggernaut-flux-lora",
            Self::PhotoFlux => "rundiffusion-fal/rundiffusion-photo-flux",
            Self::FluxLoraFastTraining => "fal-ai/flux-lora-fast-training",
            Self::FluxLoraPortraitTrainer => "fal-ai/flux-lora-portrait-trainer",
            Self::Veo3Fast => "fal-ai/veo3/fast",
        }
    }

    /// The owner/app part of the id, which fal's queue URLs for results use:
    /// `fal-ai/veo3/fast` -> `fal-ai/veo3`.
    pub fn queue_app(self) -> &'static str {
        let id = self.id();
        match id.match_indices('/').nth(1) {
            Some((second_slash, _)) => &id[..second_slash],
            None => id,
        }
    }

    /// A model this site uses whose queue app is `app`.
    pub fn from_queue_app(app: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|model| model.queue_app() == app)
    }

    /// What the model makes.
    pub fn output(self) -> FalOutput {
        match self {
            Self::FluxLora
            | Self::FluxLoraInpainting
            | Self::JuggernautFluxLora
            | Self::PhotoFlux => FalOutput::Image,
            Self::FluxLoraFastTraining | Self::FluxLoraPortraitTrainer => FalOutput::Training,
            Self::Veo3Fast => FalOutput::Video,
        }
    }

    /// One model for each queue app that makes `output`: where to look for a
    /// request when the model it went to is not known (an image does not
    /// record its quality).
    pub fn queue_apps_making(output: FalOutput) -> Vec<Self> {
        let mut models: Vec<Self> = Vec::new();
        for model in Self::ALL {
            let new_app = !models.iter().any(|m| m.queue_app() == model.queue_app());
            if model.output() == output && new_app {
                models.push(model);
            }
        }
        models
    }

    /// The webhook fal reports this model's results to.
    fn webhook_path(self) -> &'static str {
        match self.output() {
            FalOutput::Image => Webhooks::API_FAL_AI_IMAGE,
            FalOutput::Training => Webhooks::API_FAL_AI_TRAINING,
            FalOutput::Video => Webhooks::API_FAL_AI_VIDEO,
        }
    }
}

/// What a fal model makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FalOutput {
    Image,
    Training,
    Video,
}

/// The image quality a user picks; each is made by a different model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageQuality {
    #[default]
    High,
    Low,
    Photo,
}

impl ImageQuality {
    pub const ALL: [ImageQuality; 3] = [Self::High, Self::Low, Self::Photo];

    pub fn model(self) -> FalModel {
        match self {
            Self::High => FalModel::JuggernautFluxLora,
            Self::Low => FalModel::FluxLora,
            Self::Photo => FalModel::PhotoFlux,
        }
    }

    /// What the image forms send for it.
    pub fn value(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Low => "low",
            Self::Photo => "photo",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Low => "Low",
            Self::Photo => "Photo Realism",
        }
    }

    /// The choices for the image forms: (value, label).
    pub fn to_fields() -> Vec<(String, String)> {
        Self::ALL
            .iter()
            .map(|quality| (quality.value().to_string(), quality.label().to_string()))
            .collect()
    }
}

// ------------------------------------------------------------------ requests

/// A request body for one of fal's models.
pub trait FalRequest: Serialize {
    /// The model the request is for.
    fn model(&self) -> FalModel;
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Lora {
    pub path: String,
    pub scale: f32,
}

/// An image request (the flux-lora family of models).
#[derive(Serialize, Debug)]
pub struct ImageRequest {
    pub prompt: String,
    pub image_size: ImageSize,
    pub num_inference_steps: u16,
    pub guidance_scale: f32,
    pub num_images: u8,
    pub enable_safety_checker: bool,
    pub output_format: ImageFormat,
    pub loras: Vec<Lora>,
    pub photo_lora_scale: f32,
    #[serde(skip_serializing)]
    pub model: FalModel,
}

impl Default for ImageRequest {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            image_size: ImageSize::default(),
            num_inference_steps: 28,
            guidance_scale: 3.5,
            num_images: 1,
            enable_safety_checker: false,
            output_format: ImageFormat::default(),
            loras: vec![],
            photo_lora_scale: 1.0,
            model: FalModel::default(),
        }
    }
}

impl From<&ImageNew> for ImageRequest {
    fn from(image: &ImageNew) -> Self {
        Self {
            prompt: image.sys_prompt.as_ref().to_string(),
            image_size: image.image_size,
            num_inference_steps: image.num_inference_steps as u16,
            loras: image.loras.clone(),
            model: image.model,
            ..Self::default()
        }
    }
}

/// A LoRA training request.
#[derive(Serialize, Debug)]
pub struct TrainingRequest {
    pub images_data_url: String,
    pub trigger_word: String,
    pub steps: i32,
    pub create_mask: bool,
    pub is_style: bool,
    #[serde(skip_serializing)]
    pub model: FalModel,
}

impl TrainingRequest {
    pub fn from_training(training: &TrainingModelModel, images_data_url: Url) -> Self {
        Self {
            images_data_url: images_data_url.into_inner(),
            trigger_word: training.trigger_word.clone(),
            steps: training.steps,
            create_mask: training.create_mask,
            is_style: training.is_style,
            model: FalModel::FluxLoraFastTraining,
        }
    }
}

/// A video request (Veo3).
#[derive(Serialize, Debug)]
pub struct VideoRequest {
    pub prompt: String,
    pub negative_prompt: Option<String>,
    pub aspect_ratio: String,
    pub duration: String,
    pub enhance_prompt: bool,
    pub seed: Option<i32>,
    pub generate_audio: bool,
    #[serde(skip_serializing)]
    pub model: FalModel,
}

impl From<VideoNew> for VideoRequest {
    fn from(video: VideoNew) -> Self {
        Self {
            prompt: video.sys_prompt.into_inner(),
            negative_prompt: video.negative_prompt.into_inner(),
            aspect_ratio: video.aspect_ratio.to_fal_api(),
            duration: video.duration.to_fal_api(),
            enhance_prompt: video.enhance_prompt,
            seed: video.seed,
            generate_audio: video.generate_audio,
            model: video.model,
        }
    }
}

impl FalRequest for ImageRequest {
    fn model(&self) -> FalModel {
        self.model
    }
}

impl FalRequest for TrainingRequest {
    fn model(&self) -> FalModel {
        self.model
    }
}

impl FalRequest for VideoRequest {
    fn model(&self) -> FalModel {
        self.model
    }
}

/// Video lengths Veo3 accepts: 4, 6 or 8 seconds.
#[derive(Serialize, Debug, Clone, Default, Deserialize, EnumString)]
pub enum DurationSeconds {
    #[serde(rename = "04s")]
    #[strum(to_string = "04")]
    Four,
    #[serde(rename = "06s")]
    #[strum(to_string = "06")]
    Six,
    #[serde(rename = "08s")]
    #[strum(to_string = "08")]
    #[default]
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

/// Where a request is in fal's queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum QueueStatus {
    InQueue,
    InProgress,
    Completed,
    /// A status fal added after this code was written: treated as running.
    #[serde(other)]
    Other,
}

/// fal's answer to a status check. A request that failed is `Completed`,
/// with an `error`.
#[derive(Debug, Clone, Deserialize)]
pub struct RequestStatus {
    pub status: QueueStatus,
    #[serde(default)]
    pub error: Option<String>,
}

// ------------------------------------------------------------------ webhooks

/// What fal posts to a webhook when a request is done.
#[derive(Debug, Deserialize)]
pub struct FalWebhook {
    pub request_id: String,
    pub status: FalWebhookStatus,
    /// The model's output; missing when fal could not send it as JSON.
    pub payload: Option<serde_json::Value>,
    /// Why the payload is missing.
    pub payload_error: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum FalWebhookStatus {
    Ok,
    Error,
}

/// A file fal made.
#[derive(Debug, Deserialize)]
pub struct OutputFile {
    pub url: String,
}

/// The output of an image model.
#[derive(Debug, Deserialize)]
pub struct ImageOutput {
    pub images: Vec<OutputFile>,
}

impl ImageOutput {
    pub fn image_url(self) -> Option<String> {
        self.images.into_iter().next().map(|image| image.url)
    }
}

/// The output of a LoRA training.
#[derive(Debug, Deserialize)]
pub struct TrainingOutput {
    pub diffusers_lora_file: OutputFile,
}

impl TrainingOutput {
    pub fn lora_url(self) -> String {
        self.diffusers_lora_file.url
    }
}

/// The output of a video model.
#[derive(Debug, Deserialize)]
pub struct VideoOutput {
    pub video: OutputFile,
}

impl VideoOutput {
    pub fn video_url(self) -> String {
        self.video.url
    }
}

// ------------------------------------------------------------------ client

/// `settings.fal_ai` in the config files.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct FalAiSettings {
    fal_key: String,
    fal_queue_url: String,
    /// How the webhook URL is passed to fal's queue: "?fal_webhook=".
    webhook_url: String,
    /// This site's public address, which fal sends its webhooks to. fal
    /// cannot reach localhost, so a local server only gets its webhooks
    /// through a public tunnel (cloudflared, ngrok) set here.
    webhook_base_url: String,
    /// Where fal publishes the keys its webhooks are signed with.
    fal_jwks_url: String,
    /// What happens to a webhook that fails the signature check.
    webhook_verify: WebhookVerify,
}

/// What happens to a fal webhook that fails the signature check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WebhookVerify {
    /// It is refused with a 401.
    #[default]
    Enforce,
    /// It is accepted and logged, for a first deploy.
    Log,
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

#[derive(Debug, Clone)]
pub struct FalAiClient {
    http: ReqwestClient,
    key: String,
    /// fal's queue, e.g. https://queue.fal.run.
    queue_url: String,
    /// How the webhook URL is passed to the queue, e.g. "?fal_webhook=".
    webhook_param: String,
    /// This site's public address, for fal's webhooks.
    webhook_base_url: String,
    webhook_verifier: FalWebhookVerifier,
    /// False only with `webhook_verify: log` in the settings: webhooks that
    /// fail the signature check are then accepted and logged.
    enforce_webhook_signatures: bool,
}

impl FalAiClient {
    pub fn new(settings: &FalAiSettings) -> Self {
        let http = http_client(FAL_REQUEST_TIMEOUT);
        Self {
            webhook_verifier: FalWebhookVerifier::new(http.clone(), settings.fal_jwks_url.clone()),
            http,
            key: settings.fal_key.clone(),
            queue_url: settings.fal_queue_url.trim_end_matches('/').to_string(),
            webhook_param: settings.webhook_url.clone(),
            webhook_base_url: settings.webhook_base_url.trim_end_matches('/').to_string(),
            enforce_webhook_signatures: settings.webhook_verify == WebhookVerify::Enforce,
        }
    }

    /// Where to submit a request for `model`, telling fal which webhook to call
    /// when it is done. The webhook URL names the model's queue app, so a
    /// result fal sends without a payload can be fetched.
    fn submit_url(&self, model: FalModel) -> String {
        let webhook = format!(
            "{}{}{}?app={}",
            self.webhook_base_url,
            Webhooks::BASE,
            model.webhook_path(),
            model.queue_app()
        );
        format!(
            "{}/{}{}{}",
            self.queue_url,
            model.id(),
            self.webhook_param,
            urlencoding::encode(&webhook)
        )
    }

    /// Puts a request in fal's queue.
    pub async fn submit<V, R>(&self, body: &V) -> Result<R, FalAiClientError>
    where
        V: FalRequest,
        R: DeserializeOwned,
    {
        let response = self
            .http
            .post(self.submit_url(body.model()))
            .header("Authorization", format!("Key {}", self.key))
            .json(body)
            .send()
            .await?;
        read_json(response).await
    }

    /// [`Self::submit`], tried up to `retries` more times, but only when fal
    /// certainly did not take the job (see [`FalAiClientError::is_retryable`]):
    /// sending again after a timeout could start, and bill, a second job.
    pub async fn submit_with_retries<V, R>(
        &self,
        body: &V,
        retries: usize,
    ) -> Result<R, FalAiClientError>
    where
        V: FalRequest,
        R: DeserializeOwned,
    {
        let delays = ExponentialBackoff::from_millis(300)
            .factor(2)
            .max_delay(Duration::from_secs(3))
            .take(retries)
            .map(|delay| delay.mul_f64(rand::rng().random_range(0.8..1.2)));
        RetryIf::spawn(
            delays,
            || async {
                self.submit::<V, R>(body)
                    .await
                    .inspect_err(|err| tracing::warn!(error = %err, "fal request failed"))
            },
            FalAiClientError::is_retryable,
        )
        .await
    }

    /// Sends every image at once; the ones that fail in a way worth retrying
    /// are sent once more. Returns the accepted images, each with its fal
    /// request id.
    pub async fn send_images(&self, images: &ImageNewList) -> ImageNewList {
        let (mut accepted, retry) = self.send_images_once(images.as_ref()).await;
        if !retry.is_empty() {
            let (accepted_on_retry, _) = self.send_images_once(&retry).await;
            accepted.extend(accepted_on_retry);
        }
        ImageNewList::new(accepted)
    }

    /// Sends each image once. Returns the accepted images and the ones worth
    /// sending again.
    async fn send_images_once(&self, images: &[ImageNew]) -> (Vec<ImageNew>, Vec<ImageNew>) {
        let requests = images.iter().map(|image| async move {
            let sent = self
                .submit::<_, QueueResponse>(&ImageRequest::from(image))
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

    /// Fetches the output of a finished request.
    pub async fn request_result<T: DeserializeOwned>(
        &self,
        model: FalModel,
        request_id: &str,
    ) -> Result<T, FalAiClientError> {
        let response = self
            .http
            .get(self.request_url(model, request_id, ""))
            .header("Authorization", format!("Key {}", self.key))
            .send()
            .await?;
        read_json(response).await
    }

    /// Where a request is in fal's queue, and whether it failed.
    pub async fn request_status(
        &self,
        model: FalModel,
        request_id: &str,
    ) -> Result<RequestStatus, FalAiClientError> {
        let response = self
            .http
            .get(self.request_url(model, request_id, "/status"))
            .header("Authorization", format!("Key {}", self.key))
            .send()
            .await?;
        read_json(response).await
    }

    /// Asks fal to cancel a request. One still queued never runs; one already
    /// running may still finish.
    pub async fn cancel(&self, model: FalModel, request_id: &str) -> Result<(), FalAiClientError> {
        let response = self
            .http
            .put(self.request_url(model, request_id, "/cancel"))
            .header("Authorization", format!("Key {}", self.key))
            .send()
            .await?;
        read_json::<serde_json::Value>(response).await.map(drop)
    }

    /// fal's URL for one request: `<queue>/<queue app>/requests/<id><rest>`.
    fn request_url(&self, model: FalModel, request_id: &str, rest: &str) -> String {
        format!(
            "{}/{}/requests/{request_id}{rest}",
            self.queue_url,
            model.queue_app()
        )
    }

    /// Accepts a webhook only if fal signed exactly these headers and body.
    pub async fn verify_webhook(
        &self,
        headers: &axum::http::HeaderMap,
        body: &[u8],
    ) -> Result<(), WebhookAuthError> {
        self.webhook_verifier.verify(headers, body).await
    }

    /// Whether a webhook that fails the signature check is refused: always,
    /// unless the settings say `webhook_verify: log`.
    pub fn enforces_webhook_signatures(&self) -> bool {
        self.enforce_webhook_signatures
    }
}

#[cfg(test)]
impl FalAiClient {
    /// A client for tests, talking to a fake fal at `queue_url`.
    pub(crate) fn for_tests(queue_url: &str) -> Self {
        Self::new(&FalAiSettings {
            fal_key: "test".into(),
            fal_queue_url: queue_url.into(),
            webhook_url: "?fal_webhook=".into(),
            fal_jwks_url: "http://unused".into(),
            webhook_base_url: "https://tunnel.example/".into(),
            webhook_verify: WebhookVerify::Enforce,
        })
    }
}

/// The JSON body of a successful answer from fal; any other status is a
/// rejection carrying fal's message.
async fn read_json<T: DeserializeOwned>(
    response: reqwest::Response,
) -> Result<T, FalAiClientError> {
    let status = response.status();
    if !status.is_success() {
        let message = fal_error_message(&response.text().await.unwrap_or_default());
        return Err(FalAiClientError::Rejected {
            status: status.as_u16(),
            message,
        });
    }
    Ok(response.json::<T>().await?)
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
        FalAiClient::for_tests(queue_url)
    }

    fn images(prompts: &[&str]) -> ImageNewList {
        ImageNewList::new(
            prompts
                .iter()
                .map(|prompt| ImageNew {
                    pid: uuid::Uuid::new_v4(),
                    sys_prompt: SysPrompt::new(*prompt),
                    ..Default::default()
                })
                .collect(),
        )
    }

    fn video(prompt: &str) -> VideoRequest {
        VideoRequest {
            prompt: prompt.into(),
            negative_prompt: None,
            aspect_ratio: "16:9".into(),
            duration: DurationSeconds::default().to_fal_api(),
            enhance_prompt: false,
            seed: None,
            generate_audio: false,
            model: FalModel::Veo3Fast,
        }
    }

    fn sorted(received: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
        let mut prompts = received.lock().unwrap().clone();
        prompts.sort();
        prompts
    }

    #[tokio::test]
    async fn resends_only_the_images_fal_rejected() {
        let (url, received) = fake_fal(HashMap::from([("p1", 1), ("p3", 1)])).await;
        let images = images(&["p0", "p1", "p2", "p3"]);

        let accepted = client(&url).send_images(&images).await;

        let pids =
            |list: &ImageNewList| list.as_ref().iter().map(|i| i.pid).collect::<HashSet<_>>();
        assert_eq!(accepted.as_ref().len(), 4, "each image exactly once");
        assert_eq!(pids(&accepted), pids(&images));
        assert!(accepted
            .as_ref()
            .iter()
            .all(|i| i.fal_ai_request_id.is_some()));
        // Four first tries plus one retry each for p1 and p3.
        assert_eq!(sorted(&received), ["p0", "p1", "p1", "p2", "p3", "p3"]);
    }

    #[tokio::test]
    async fn leaves_out_images_rejected_twice() {
        let (url, received) = fake_fal(HashMap::from([("p0", 2)])).await;

        let accepted = client(&url).send_images(&images(&["p0", "p1"])).await;

        assert_eq!(accepted.as_ref().len(), 1);
        assert_eq!(accepted.as_ref()[0].sys_prompt.as_ref(), "p1");
        assert_eq!(sorted(&received), ["p0", "p0", "p1"]);
    }

    #[tokio::test]
    async fn does_not_resend_an_image_fal_found_invalid() {
        let (url, received) = fake_fal(HashMap::new()).await;

        let accepted = client(&url).send_images(&images(&["p0", "invalid1"])).await;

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
            .submit_with_retries::<_, QueueResponse>(&video("invalid video"), 3)
            .await;
        let busy = client
            .submit_with_retries::<_, QueueResponse>(&video("busy"), 3)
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
        assert!(!FalAiClientError::RequestFailed("no url".into()).is_retryable());
        assert_eq!(
            fal_error_message("upstream timed out"),
            "upstream timed out"
        );
    }

    #[test]
    fn models_know_their_queue_app() {
        assert_eq!(FalModel::Veo3Fast.queue_app(), "fal-ai/veo3");
        assert_eq!(FalModel::FluxLoraInpainting.queue_app(), "fal-ai/flux-lora");
        assert_eq!(
            FalModel::JuggernautFluxLora.queue_app(),
            "rundiffusion-fal/juggernaut-flux-lora"
        );
        assert_eq!(
            FalModel::from_queue_app("fal-ai/flux-lora-fast-training"),
            Some(FalModel::FluxLoraFastTraining)
        );
        assert_eq!(FalModel::from_queue_app("evil/app"), None);
    }

    #[test]
    fn submissions_name_the_webhook_and_app() {
        assert_eq!(
            client("https://queue.fal.run").submit_url(FalModel::Veo3Fast),
            "https://queue.fal.run/fal-ai/veo3/fast?fal_webhook=\
             https%3A%2F%2Ftunnel.example%2Fapi%2Fwebhooks%2Ffal-ai%2Fvideo%3Fapp%3Dfal-ai%2Fveo3"
        );
        let training = client("https://queue.fal.run").submit_url(FalModel::FluxLoraFastTraining);
        assert!(training.contains("fal-ai%2Ftraining%3Fapp%3Dfal-ai%2Fflux-lora-fast-training"));
    }

    #[test]
    fn image_qualities_match_the_form_values() {
        for quality in ImageQuality::ALL {
            assert_eq!(serde_json::to_value(quality).unwrap(), quality.value());
        }
        let fields = ImageQuality::to_fields();
        assert_eq!(fields[0], ("high".into(), "High".into()));
        assert_eq!(ImageQuality::Low.model(), FalModel::FluxLora);
        assert!(serde_json::from_value::<ImageQuality>("ultra".into()).is_err());
    }

    #[test]
    fn request_bodies_use_fal_field_names() {
        let image = serde_json::to_value(ImageRequest {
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
    fn outputs_need_only_the_url() {
        let image: ImageOutput =
            serde_json::from_value(serde_json::json!({ "images": [{ "url": "u" }] })).unwrap();
        assert_eq!(image.image_url().as_deref(), Some("u"));
        let training: TrainingOutput = serde_json::from_value(serde_json::json!({
            "diffusers_lora_file": { "url": "lora" }
        }))
        .unwrap();
        assert_eq!(training.lora_url(), "lora");
        let webhook: FalWebhook = serde_json::from_value(serde_json::json!({
            "request_id": "r", "status": "ERROR", "error": "Invalid status code: 422"
        }))
        .unwrap();
        assert_eq!(webhook.status, FalWebhookStatus::Error);
        assert!(webhook.payload.is_none());
    }

    #[test]
    fn reads_fal_status_answers() {
        let status =
            |json: serde_json::Value| serde_json::from_value::<RequestStatus>(json).unwrap();
        let queued = status(serde_json::json!({ "status": "IN_QUEUE", "queue_position": 3 }));
        assert_eq!(queued.status, QueueStatus::InQueue);
        let failed = status(serde_json::json!({
            "status": "COMPLETED", "error": "boom", "error_type": "runner_server_error"
        }));
        assert_eq!(failed.status, QueueStatus::Completed);
        assert_eq!(failed.error.as_deref(), Some("boom"));
        let new_status = status(serde_json::json!({ "status": "PAUSED" }));
        assert_eq!(new_status.status, QueueStatus::Other);
    }

    #[test]
    fn each_queue_app_is_looked_in_once() {
        let apps = |output| {
            FalModel::queue_apps_making(output)
                .into_iter()
                .map(FalModel::queue_app)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            apps(FalOutput::Image),
            [
                "fal-ai/flux-lora",
                "rundiffusion-fal/juggernaut-flux-lora",
                "rundiffusion-fal/rundiffusion-photo-flux"
            ]
        );
        assert_eq!(apps(FalOutput::Video), ["fal-ai/veo3"]);
        assert_eq!(
            apps(FalOutput::Training),
            [
                "fal-ai/flux-lora-fast-training",
                "fal-ai/flux-lora-portrait-trainer"
            ]
        );
        // Every image quality's model is among the image apps.
        for quality in ImageQuality::ALL {
            assert!(apps(FalOutput::Image).contains(&quality.model().queue_app()));
        }
    }
}
