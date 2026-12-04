//! Website images are stored by key, the path in the `replicapixel-web` bucket
//! and under `assets/static/images/web` (see `src/domain/web_images.rs` in the
//! app), not by URL:
//!
//! 1. Full CloudFront or S3 URLs of the bucket in "Packs" become keys.
//! 2. The headshots and corporate-headshots packs pointed at images that were
//!    never in the bucket; they get the files that are in the repo.

use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::ConnectionTrait;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Start of a CloudFront or S3 URL of the `replicapixel-web` bucket.
const BUCKET_URL: &str =
    r"^https?://(d2npyy9ae7osp9\.cloudfront\.net|replicapixel-web\.s3[a-z0-9.-]*\.amazonaws\.com)/";

/// Packs whose images were missing from the bucket: the folder under `packs/`
/// and the files there, the first being the cover.
const MISSING_IMAGE_PACKS: [(&str, &[&str]); 2] = [
    (
        "headshots",
        &[
            "b540670f-f96d-4337-9969-c8316484f9d4.webp",
            "27661c19-5a9b-4f91-a1eb-3210b52b6ac2.webp",
            "54d90f39-a191-45b6-850b-ab17915e8993.webp",
            "6572c1e2-2fe9-412e-8ec9-5efb80272178.webp",
            "67e826c2-0f52-486b-9704-f4139361a673.webp",
            "b5a35513-eaa0-43c9-a7f5-1a280ad62524.webp",
        ],
    ),
    (
        "corporate-headshots",
        &[
            "4d054d10-aa2a-4eda-a4ac-eee8e798297c.webp",
            "17ce7822-40d6-41e2-a092-03cd39540d77.webp",
            "25cf9035-d7b6-4048-9410-b5da82a3a755.webp",
            "72895adc-2380-4cab-89fb-3af948a7f279.webp",
            "8a6225d3-055b-4eae-b973-c1eb4d2e8218.webp",
            "9b5b6c9b-5657-4105-ac71-918b767c7a39.webp",
            "9f4f9303-c829-4ca2-88a7-e2fe6028777c.webp",
            "f9368dd2-c75c-42dc-a6aa-f2137519fedc.webp",
        ],
    ),
];

/// SQL for the key of `value` when it is a bucket URL: its path without the
/// query string, with "+" (S3's space) and "%20" turned into spaces.
/// Any other value is left as it is.
fn key_of(value: &str) -> String {
    format!(
        "CASE WHEN {value} ~ '{BUCKET_URL}' \
         THEN replace(replace(regexp_replace({value}, '{BUCKET_URL}([^?#]*).*$', '\\2'), '+', ' '), '%20', ' ') \
         ELSE {value} END"
    )
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // "Packs" is created by the Prisma schema; without it there is nothing to update.
        if !manager.has_table("Packs").await? {
            return Ok(());
        }
        let db = manager.get_connection();

        db.execute_unprepared(&format!(
            r#"UPDATE "Packs" SET
                 main_image = {main_image},
                 images = COALESCE(
                   (SELECT array_agg({image} ORDER BY i) FROM unnest(images) WITH ORDINALITY AS t(u, i)),
                   images)
               WHERE main_image ~ '{BUCKET_URL}'
                  OR EXISTS (SELECT 1 FROM unnest(images) AS u WHERE u ~ '{BUCKET_URL}')"#,
            main_image = key_of("main_image"),
            image = key_of("u"),
        ))
        .await?;

        for (folder, files) in MISSING_IMAGE_PACKS {
            let keys: Vec<String> = files
                .iter()
                .map(|file| format!("'packs/{folder}/{file}'"))
                .collect();
            db.execute_unprepared(&format!(
                r#"UPDATE "Packs" SET main_image = {cover}, images = ARRAY[{keys}]
                   WHERE main_image LIKE 'packs/{folder}/%'"#,
                cover = keys[0],
                keys = keys.join(", "),
            ))
            .await?;
        }
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        // Keys work with every image source, so there is nothing to undo.
        Ok(())
    }
}
