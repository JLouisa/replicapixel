use derive_more::Constructor;
use loco_rs::prelude::*;
use serde::{Deserialize, Serialize};

use crate::domain::domain_services::settlement::{self, CopyOutcome};
use crate::models::{_entities::sea_orm_active_enums::Status, VideoModel};

/// Copies a finished fal.ai video, and a thumbnail made from it, into S3 and
/// marks it Completed. A copy that fails is tried again by the queue (in
/// `BackgroundQueue` mode) and by the `settle_stuck` task, which refunds it if
/// it never works.
pub struct DownloadWorker {
    pub ctx: AppContext,
}

#[derive(Deserialize, Debug, Serialize, Constructor)]
pub struct DownloadWorkerArgs {
    pub video_model_pid: Uuid,
}

#[async_trait]
impl BackgroundWorker<DownloadWorkerArgs> for DownloadWorker {
    fn build(ctx: &AppContext) -> Self {
        Self { ctx: ctx.clone() }
    }

    async fn perform(&self, args: DownloadWorkerArgs) -> Result<()> {
        let video = VideoModel::find_by_pid(&self.ctx.db, args.video_model_pid).await?;
        if video.status != Status::Processing {
            return Ok(());
        }
        match settlement::copy_video(&self.ctx, &video, false).await? {
            CopyOutcome::TryAgain(err) => Err(err),
            CopyOutcome::Completed | CopyOutcome::Refunded | CopyOutcome::AlreadySettled => Ok(()),
        }
    }
}
