use derive_more::Constructor;
use loco_rs::prelude::*;
use serde::{Deserialize, Serialize};

use crate::domain::domain_services::settlement::{self, CopyOutcome};
use crate::models::{_entities::sea_orm_active_enums::Status, ImageModel};

/// Copies a finished fal.ai image into S3 and marks it Completed.
///
/// This used to happen in the browser (`uploadImageFromUrlToS3` in lib.js),
/// so an image only reached S3 if the user happened to have the album open.
/// fal.ai URLs expire, so the copy now runs server-side as soon as the
/// webhook reports the image, the same way `DownloadWorker` handles videos.
/// A copy that fails is tried again by the queue (in `BackgroundQueue` mode)
/// and by the `settle_stuck` task, which refunds it if it never works.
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
        match settlement::copy_image(&self.ctx, &image, false).await? {
            CopyOutcome::TryAgain(err) => Err(err),
            CopyOutcome::Completed | CopyOutcome::Refunded | CopyOutcome::AlreadySettled => Ok(()),
        }
    }
}
