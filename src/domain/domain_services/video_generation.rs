use bytes::Bytes;
use derive_more::Constructor;
use loco_rs::prelude::*;
use std::process::Stdio;
use thiserror::Error;
use tokio::process::Command;

use crate::{
    domain::domain_services::image_generation::{refund_after_failure, MediaGenerationError},
    models::{
        _entities::sea_orm_active_enums::AspectRatio, images::UserPrompt, videos::VideoNew,
        UserCreditEntity, UserCreditModel, UserModel, VideoModel,
    },
    service::fal_ai::fal_client::{
        download_client, FalAiClient, FalAiClientError, FalModel, QueueResponse, VideoRequest,
    },
};

#[derive(Debug, Error)]
pub enum VideoProcessingError {
    #[error("FFmpeg library error: {0}")]
    FfmpegError(String),
    #[error("Task panicked or was cancelled")]
    JoinError(#[from] tokio::task::JoinError),
    #[error("The provided video file does not contain a video stream")]
    VideoStreamNotFound,
    #[error("Failed to find a suitable frame in the video")]
    FrameNotFound,
    #[error("Failed to media from Fal API: {0}")]
    FalAiClientErr(#[from] FalAiClientError),
    #[error("Storage error: {0}")]
    StorageError(#[from] loco_rs::storage::StorageError),
}

#[derive(Debug, Clone, Constructor)]
pub struct VideoAndImageBytes {
    pub video_bytes: Bytes,
    pub image_bytes: Vec<u8>,
}
pub trait VideoGenerationTrait {
    fn formatted_prompt(&self) -> UserPrompt;
    fn aspect_ratio(&self) -> AspectRatio;
    fn cost(&self) -> i32;
    fn fal_model(&self) -> FalModel;
    fn process(self, user: &UserModel) -> VideoNew;
}

pub struct VideoGenerationService;

impl VideoGenerationService {
    pub async fn generate(
        ctx: &AppContext,
        fal_ai_client: &FalAiClient,
        request: impl VideoGenerationTrait,
        user: &UserModel,
    ) -> Result<(UserCreditModel, VideoModel), MediaGenerationError> {
        let video_request = request.process(user);
        let cost = video_request.cost();
        // fal's Veo3 only makes 16:9 and 9:16 videos.
        if video_request.aspect_ratio == AspectRatio::Square {
            return Err(MediaGenerationError::UnsupportedVideoFormat);
        }

        // 1. Take the credits first, in one conditional update, so two requests
        //    at the same time cannot both spend the same credits.
        let credits = UserCreditEntity::spend_credits(&ctx.db, user.id, cost)
            .await?
            .ok_or(MediaGenerationError::InsufficientCredits)?;

        // 2. Send to fal, with no database transaction open during the request.
        let body = VideoRequest::from(video_request.clone());
        let queued = match fal_ai_client
            .submit_with_retries::<_, QueueResponse>(&body, 3)
            .await
        {
            Ok(queued) => queued,
            Err(err) => {
                refund_after_failure(ctx, user.id, cost, 0).await;
                return Err(err.into());
            }
        };

        // 3. Save the video. If that fails, the user would never see it, so
        //    they get their credits back.
        match video_request.save(&ctx.db, &queued).await {
            Ok(video) => Ok((credits, video)),
            Err(err) => {
                refund_after_failure(ctx, user.id, cost, 0).await;
                Err(err.into())
            }
        }
    }

    pub async fn download_video(
        ctx: &AppContext,
        video_model: &VideoModel,
    ) -> Result<Bytes, FalAiClientError> {
        let url = video_model
            .video_url_fal
            .clone()
            .ok_or_else(|| FalAiClientError::RequestFailed("Video url not found".into()))?;
        let video_bytes = download_client()
            .get(&url)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        let key = video_model.storage_key();
        ctx.storage
            .upload(std::path::Path::new(&key), &video_bytes)
            .await?;
        Ok(video_bytes)
    }

    pub async fn process_video_in_memory(
        ctx: &AppContext,
        video_model: &VideoModel,
    ) -> Result<VideoAndImageBytes, VideoProcessingError> {
        // 1. Download video directly to memory
        let video_bytes = Self::download_video(ctx, video_model).await?;

        // 2. Extract thumbnail
        let image_thumb = Self::extract_thumbnail(video_model).await?;

        // 3. Return video and thumbnail
        Ok(VideoAndImageBytes::new(video_bytes, image_thumb))
    }

    /// A JPEG of the frame at 1s of the downloaded video.
    async fn extract_thumbnail(video_model: &VideoModel) -> Result<Vec<u8>, VideoProcessingError> {
        let path = format!("storage/{}", video_model.storage_key());
        let child = Command::new("ffmpeg")
            .args([
                "-i",
                &path,
                "-ss",
                "00:00:01.000",
                "-frames:v",
                "1",
                "-f",
                "mjpeg",
                "-v",
                "error",
                "pipe:1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                VideoProcessingError::FfmpegError(format!("Failed to spawn ffmpeg: {}", e))
            })?;

        let output_result = child.wait_with_output().await;
        let output = output_result.map_err(|e| {
            VideoProcessingError::FfmpegError(format!("Failed to wait for ffmpeg: {}", e))
        })?;

        // Check FFmpeg's exit status
        if !output.status.success() {
            let stderr_string = String::from_utf8_lossy(&output.stderr);
            if !stderr_string.trim().is_empty() {
                return Err(VideoProcessingError::FfmpegError(format!(
                    "ffmpeg failed with status {}. Stderr: {}",
                    output.status, stderr_string
                )));
            } else {
                if output.stdout.is_empty() {
                    return Err(VideoProcessingError::FfmpegError(format!(
                    "ffmpeg exited with status {} and produced no output. This may indicate a pipe or memory issue.",
                    output.status
                )));
                }
            }
        }

        // If we have no thumbnail, it's an error, even if the exit code was 0.
        if output.stdout.is_empty() {
            let stderr_string = String::from_utf8_lossy(&output.stderr);
            return Err(VideoProcessingError::FfmpegError(format!(
                "ffmpeg succeeded but produced no thumbnail. Stderr: {}",
                stderr_string
            )));
        }

        Ok(output.stdout)
    }
}
