use derive_more::Constructor;
use loco_rs::{prelude::*, storage::StorageError};
use serde::{Deserialize, Serialize};

use crate::models::{_entities::sea_orm_active_enums::Status, ImageActiveModel, ImageModel};
use crate::service::fal_ai::fal_client::download_client;

/// Copies a finished fal.ai image into S3 and marks it Completed.
///
/// This used to happen in the browser (`uploadImageFromUrlToS3` in lib.js),
/// so an image only reached S3 if the user happened to have the album open.
/// fal.ai URLs expire, so the copy now runs server-side as soon as the
/// webhook reports the image, the same way `DownloadWorker` handles videos.
pub struct ImageCopyWorker {
    pub ctx: AppContext,
}

#[derive(Deserialize, Debug, Serialize, Constructor)]
pub struct ImageCopyWorkerArgs {
    pub image_pid: Uuid,
}

#[async_trait]
impl BackgroundWorker<ImageCopyWorkerArgs> for ImageCopyWorker {
    fn build(ctx: &AppContext) -> Self {
        Self { ctx: ctx.clone() }
    }

    async fn perform(&self, args: ImageCopyWorkerArgs) -> Result<()> {
        let image = ImageModel::find_by_pid(&self.ctx.db, &args.image_pid).await?;

        // Already copied (e.g. by the old dashboard's in-browser upload) or failed.
        if image.status != Status::Processing {
            return Ok(());
        }
        let Some(source_url) = image.image_url_fal.clone() else {
            return Ok(());
        };

        let response = download_client()
            .get(&source_url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| Error::Message(format!("Fetching fal image {} failed: {e}", image.pid)))?;
        let bytes = response
            .bytes()
            .await
            .map_err(|e| Error::Message(format!("Reading fal image {} failed: {e}", image.pid)))?;

        let aws = self
            .ctx
            .storage
            .as_store("aws")
            .ok_or_else(|| StorageError::StoreNotFound("aws store not found".to_string()))?;
        aws.upload(std::path::Path::new(&image.image_s3_key), &bytes)
            .await?;

        ImageActiveModel::from(image)
            .upload_s3_completed(&self.ctx.db)
            .await?;
        Ok(())
    }
}
