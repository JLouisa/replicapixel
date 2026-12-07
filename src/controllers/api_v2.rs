//! JSON API for the SolidJS studio (`frontendv2`).
//!
//! The Tera dashboard received its data inside rendered HTML. These endpoints
//! return the same view models as JSON, reusing the same loaders and domain
//! services. The HTML endpoints stay untouched so the Tera dashboard keeps
//! working as a fallback.
//!
//! Lists are paginated with a stable cursor: newest first by `id`, and `after`
//! is the `pid` of the last item already shown. (The HTML infinite scroll
//! mixed `updated_at` and `id` ordering, which could skip or repeat items.)
#![allow(clippy::missing_errors_doc)]
use std::collections::HashMap;

use axum::{
    debug_handler,
    extract::Query,
    http::{header, StatusCode},
    response::IntoResponse,
    Extension, Json,
};
use loco_rs::{controller::ErrorDetail, prelude::*};
use sea_orm::{QueryFilter, QueryOrder, QuerySelect};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::{
    controllers::{images::ImageGenRequestParams, video::VIDEO_COST_PER_SECOND},
    domain::{
        cookie::{AppCookie, CookieTrait},
        domain_services::{
            account_deletion::AccountDeletionService, image_generation::ImageGenerationService,
            video_generation::VideoGenerationService,
        },
        features::{FeatureView, FeatureViewList},
        website::Website,
    },
    middleware::i18nv2::LangEngine,
    models::{
        _entities::{images, sea_orm_active_enums::ImageSize, training_models, videos},
        feature_request::FeatureParams,
        images::ImagesModelList,
        join::{
            user_credits_models::load_user_and_one_training_model,
            user_pack::{load_user_and_one_pack, load_user_one_training_model_one_pack},
        },
        packs::PackDomain,
        users::{PasswordChangeParams, UserPid},
        videos::{VideoGenRequestParams, VideoModelList},
        FeatureRequestActiveModel, FeatureRequestModel, FeatureVoteModel, PackModel, PlanModel,
        TrainingModelModel, TransactionModel, UserCreditModel, UserModel, UserSettingsModel,
    },
    service::{
        aws::s3::AwsS3,
        fal_ai::fal_client::{DurationSeconds, FalAiClient},
        redis::{load_cached_web, RedisCacheDriver},
    },
    views::{
        auth::{UserCreditsView, UserView},
        dashboard::TransactionViewList,
        images::{ImageView, ImageViewList},
        packs::PackViewList,
        settings::UserSettingsView,
        training_models::TrainingModelView,
        videos::VideoView,
    },
};

const PAGE_SIZE: u64 = 30;
const MAX_STATUS_IDS: usize = 100;

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v2")
        .add("/session", get(session))
        .add("/config", get(config))
        .add("/models", get(models))
        .add("/models/status", get(models_status))
        .add("/models/{id}", get(model))
        .add("/images", get(images_list))
        .add("/images/status", get(images_status))
        .add("/images/generate", post(images_generate))
        .add("/images/{pid}", get(image))
        .add("/images/{pid}/favorite", patch(image_favorite))
        .add("/videos", get(videos_list))
        .add("/videos/status", get(videos_status))
        .add("/videos/generate", post(videos_generate))
        .add("/videos/{pid}", get(video))
        .add("/packs", get(packs))
        .add("/packs/generate", post(packs_generate))
        .add("/features", get(features).post(feature_add))
        .add("/features/{id}/vote", patch(feature_vote))
        .add("/orders", get(orders))
        .add("/auth/password-change", post(password_change))
        .add("/account", delete(account_delete))
}

// ------------------------------------------------------------------ helpers

fn bad_request(message: &str) -> Error {
    Error::CustomError(StatusCode::BAD_REQUEST, ErrorDetail::new("bad_request", message))
}

/// The logged-in user. A JWT whose user no longer exists (for example after
/// account deletion) is treated as logged out, so the app redirects to login.
async fn current_user(ctx: &AppContext, auth: &auth::JWT) -> Result<UserModel> {
    UserModel::find_by_pid(&ctx.db, &auth.claims.pid)
        .await
        .map_err(|_| Error::Unauthorized("Session expired".to_string()))
}

async fn credits_view(ctx: &AppContext, user_id: i32) -> Result<UserCreditsView> {
    Ok(UserCreditModel::find_by_user_id(&ctx.db, user_id).await?.into())
}

/// Comma-separated ids from `?ids=` / `?pids=`, capped to keep queries small.
fn parse_list<T: std::str::FromStr>(raw: &str) -> Result<Vec<T>> {
    let items = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<T>().map_err(|_| bad_request("Invalid id in list")))
        .collect::<Result<Vec<T>>>()?;
    if items.len() > MAX_STATUS_IDS {
        return Err(bad_request("Too many ids"));
    }
    Ok(items)
}

#[derive(Serialize)]
struct Page<T> {
    items: Vec<T>,
    next_cursor: Option<Uuid>,
}

#[derive(Serialize)]
struct Generated<T> {
    items: Vec<T>,
    credits: UserCreditsView,
}

#[derive(Deserialize)]
struct CursorQuery {
    after: Option<Uuid>,
    album: Option<String>,
}

#[derive(Deserialize)]
struct IdsQuery {
    ids: Option<String>,
    pids: Option<String>,
}

async fn image_views(
    rows: Vec<crate::models::ImageModel>,
    s3: &AwsS3,
    cache: &RedisCacheDriver,
) -> Vec<ImageView> {
    let list: ImageViewList = ImagesModelList::new(rows).into();
    list.populate_s3_pre_urls(s3, cache).await.into_inner()
}

async fn video_views(
    rows: Vec<crate::models::VideoModel>,
    s3: &AwsS3,
    cache: &RedisCacheDriver,
) -> Vec<VideoView> {
    VideoModelList::new(rows)
        .into_view(cache, s3)
        .await
        .into_inner()
}

// ------------------------------------------------------------- session/config

#[derive(Serialize)]
struct SessionResponse {
    user: UserView,
    credits: UserCreditsView,
    settings: UserSettingsView,
}

#[debug_handler]
async fn session(auth: auth::JWT, State(ctx): State<AppContext>) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let credits = credits_view(&ctx, user.id).await?;
    let settings = UserSettingsModel::find_by_user_id(&ctx.db, user.id).await?;
    format::json(SessionResponse {
        user: user.into(),
        credits,
        settings: settings.into(),
    })
}

#[debug_handler]
async fn config(Extension(website): Extension<Website>) -> Result<Response> {
    let policy = &website.website_routes.policy;
    // Every video gets the default length (VideoGenRequestParams skips it).
    let video_seconds = DurationSeconds::default().to_int();
    format::json(serde_json::json!({
        "website_name": website.website_basic_info.name,
        "image_sizes": website.website_fields.image_sizes,
        "quality_models": website.website_fields.quality_model,
        "create_model": website.website_fields.create_model,
        "video_seconds": video_seconds,
        "video_cost": video_seconds * VIDEO_COST_PER_SECOND,
        "policy": {
            "privacy": policy.privacy,
            "terms": policy.terms,
            "model_consent": policy.model_consent,
        },
    }))
}

// ------------------------------------------------------------------ models

#[debug_handler]
async fn models(auth: auth::JWT, State(ctx): State<AppContext>) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let list = TrainingModelModel::find_all_by_user_id(&ctx.db, user.id).await?;
    format::json(list.iter().map(TrainingModelView::from).collect::<Vec<_>>())
}

#[debug_handler]
async fn model(
    auth: auth::JWT,
    Path(id): Path<i32>,
    State(ctx): State<AppContext>,
) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let model = training_models::Entity::find_by_id(id)
        .filter(training_models::Column::UserId.eq(user.id))
        .one(&ctx.db)
        .await?
        .ok_or(Error::NotFound)?;
    format::json(TrainingModelView::from(&model))
}

/// GET /models/status?ids=1,2,3 — one poll for every training card on screen.
#[debug_handler]
async fn models_status(
    auth: auth::JWT,
    Query(query): Query<IdsQuery>,
    State(ctx): State<AppContext>,
) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let ids: Vec<i32> = parse_list(query.ids.as_deref().unwrap_or_default())?;
    let list = training_models::Entity::find()
        .filter(training_models::Column::UserId.eq(user.id))
        .filter(training_models::Column::Id.is_in(ids))
        .all(&ctx.db)
        .await?;
    format::json(list.iter().map(TrainingModelView::from).collect::<Vec<_>>())
}

// ------------------------------------------------------------------ images

/// GET /images?album=all|favorite|deleted&after={pid}
#[debug_handler]
async fn images_list(
    auth: auth::JWT,
    Query(query): Query<CursorQuery>,
    Extension(s3): Extension<AwsS3>,
    Extension(cache): Extension<RedisCacheDriver>,
    State(ctx): State<AppContext>,
) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let mut select = images::Entity::find().filter(images::Column::UserId.eq(user.id));
    select = match query.album.as_deref() {
        Some("deleted") => select.filter(images::Column::DeletedAt.is_not_null()),
        Some("favorite") => select
            .filter(images::Column::DeletedAt.is_null())
            .filter(images::Column::IsFavorite.eq(true)),
        _ => select.filter(images::Column::DeletedAt.is_null()),
    };
    if let Some(after) = query.after {
        let anchor = images::Entity::find()
            .filter(images::Column::UserId.eq(user.id))
            .filter(images::Column::Pid.eq(after))
            .one(&ctx.db)
            .await?
            .ok_or_else(|| bad_request("Unknown cursor"))?;
        select = select.filter(images::Column::Id.lt(anchor.id));
    }
    let mut rows = select
        .order_by_desc(images::Column::Id)
        .limit(PAGE_SIZE + 1)
        .all(&ctx.db)
        .await?;
    let next_cursor = if rows.len() as u64 > PAGE_SIZE {
        rows.truncate(PAGE_SIZE as usize);
        rows.last().map(|r| r.pid)
    } else {
        None
    };
    format::json(Page {
        items: image_views(rows, &s3, &cache).await,
        next_cursor,
    })
}

#[debug_handler]
async fn image(
    auth: auth::JWT,
    Path(pid): Path<Uuid>,
    Extension(s3): Extension<AwsS3>,
    Extension(cache): Extension<RedisCacheDriver>,
    State(ctx): State<AppContext>,
) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let row = images::Entity::find()
        .filter(images::Column::UserId.eq(user.id))
        .filter(images::Column::Pid.eq(pid))
        .one(&ctx.db)
        .await?
        .ok_or(Error::NotFound)?;
    let view = image_views(vec![row], &s3, &cache).await.pop();
    format::json(view)
}

/// GET /images/status?pids=a,b,c — one poll for every generating image.
#[debug_handler]
async fn images_status(
    auth: auth::JWT,
    Query(query): Query<IdsQuery>,
    Extension(s3): Extension<AwsS3>,
    Extension(cache): Extension<RedisCacheDriver>,
    State(ctx): State<AppContext>,
) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let pids: Vec<Uuid> = parse_list(query.pids.as_deref().unwrap_or_default())?;
    let rows = images::Entity::find()
        .filter(images::Column::UserId.eq(user.id))
        .filter(images::Column::Pid.is_in(pids))
        .all(&ctx.db)
        .await?;
    format::json(image_views(rows, &s3, &cache).await)
}

/// POST /images/generate — all requested images in one call (1–20); the
/// backend already sends one fal.ai request per image.
#[debug_handler]
async fn images_generate(
    auth: auth::JWT,
    State(ctx): State<AppContext>,
    Extension(fal): Extension<FalAiClient>,
    Json(mut params): Json<ImageGenRequestParams>,
) -> Result<Response> {
    params.validate()?;
    params.sanitize();
    let user_pid = UserPid::new(&auth.claims.pid);
    let (user, training_model) = match params.training_model_pid {
        Some(model_pid) => {
            let (user, model) =
                load_user_and_one_training_model(&ctx.db, &user_pid, model_pid).await?;
            (user, Some(model))
        }
        None => (current_user(&ctx, &auth).await?, None),
    };
    let (credits, created) =
        ImageGenerationService::generate(&ctx, &fal, params, &user, &training_model).await?;
    let items: ImageViewList = created.into();
    format::json(Generated {
        items: items.into_inner(),
        credits: credits.into(),
    })
}

#[derive(Serialize)]
struct FavoriteResponse {
    is_favorite: bool,
}

#[debug_handler]
async fn image_favorite(
    auth: auth::JWT,
    Path(pid): Path<Uuid>,
    State(ctx): State<AppContext>,
) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let row = images::Entity::find()
        .filter(images::Column::UserId.eq(user.id))
        .filter(images::Column::Pid.eq(pid))
        .one(&ctx.db)
        .await?
        .ok_or(Error::NotFound)?;
    let updated = row.favorite_image_toggle(&ctx.db).await?;
    format::json(FavoriteResponse {
        is_favorite: updated.is_favorite,
    })
}

// ------------------------------------------------------------------ videos

/// GET /videos?after={pid} — every non-deleted video, including ones still
/// generating (the HTML list only showed completed videos, so a new video
/// vanished on reload until it finished).
#[debug_handler]
async fn videos_list(
    auth: auth::JWT,
    Query(query): Query<CursorQuery>,
    Extension(s3): Extension<AwsS3>,
    Extension(cache): Extension<RedisCacheDriver>,
    State(ctx): State<AppContext>,
) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let mut select = videos::Entity::find()
        .filter(videos::Column::UserId.eq(user.id))
        .filter(videos::Column::DeletedAt.is_null());
    if let Some(after) = query.after {
        let anchor = videos::Entity::find()
            .filter(videos::Column::UserId.eq(user.id))
            .filter(videos::Column::Pid.eq(after))
            .one(&ctx.db)
            .await?
            .ok_or_else(|| bad_request("Unknown cursor"))?;
        select = select.filter(videos::Column::Id.lt(anchor.id));
    }
    let mut rows = select
        .order_by_desc(videos::Column::Id)
        .limit(PAGE_SIZE + 1)
        .all(&ctx.db)
        .await?;
    let next_cursor = if rows.len() as u64 > PAGE_SIZE {
        rows.truncate(PAGE_SIZE as usize);
        rows.last().map(|r| r.pid)
    } else {
        None
    };
    format::json(Page {
        items: video_views(rows, &s3, &cache).await,
        next_cursor,
    })
}

#[debug_handler]
async fn video(
    auth: auth::JWT,
    Path(pid): Path<Uuid>,
    Extension(s3): Extension<AwsS3>,
    Extension(cache): Extension<RedisCacheDriver>,
    State(ctx): State<AppContext>,
) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let row = videos::Entity::find()
        .filter(videos::Column::UserId.eq(user.id))
        .filter(videos::Column::Pid.eq(pid))
        .one(&ctx.db)
        .await?
        .ok_or(Error::NotFound)?;
    format::json(row.into_view(&cache, &s3).await)
}

/// GET /videos/status?pids=a,b
#[debug_handler]
async fn videos_status(
    auth: auth::JWT,
    Query(query): Query<IdsQuery>,
    Extension(s3): Extension<AwsS3>,
    Extension(cache): Extension<RedisCacheDriver>,
    State(ctx): State<AppContext>,
) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let pids: Vec<Uuid> = parse_list(query.pids.as_deref().unwrap_or_default())?;
    let rows = videos::Entity::find()
        .filter(videos::Column::UserId.eq(user.id))
        .filter(videos::Column::Pid.is_in(pids))
        .all(&ctx.db)
        .await?;
    format::json(video_views(rows, &s3, &cache).await)
}

#[debug_handler]
async fn videos_generate(
    auth: auth::JWT,
    State(ctx): State<AppContext>,
    Extension(fal): Extension<FalAiClient>,
    Extension(s3): Extension<AwsS3>,
    Extension(cache): Extension<RedisCacheDriver>,
    Json(mut params): Json<VideoGenRequestParams>,
) -> Result<Response> {
    params.validate()?;
    params.sanitize();
    let user = current_user(&ctx, &auth).await?;
    let (credits, video) = VideoGenerationService::generate(&ctx, &fal, params, &user).await?;
    format::json(Generated {
        items: vec![video.into_view(&cache, &s3).await],
        credits: credits.into(),
    })
}

// ------------------------------------------------------------------- packs

#[debug_handler]
async fn packs(
    State(ctx): State<AppContext>,
    Extension(cache): Extension<RedisCacheDriver>,
    LangEngine(lang): LangEngine,
) -> Result<Response> {
    let packs: PackViewList = match load_cached_web(&ctx, &lang, &cache).await {
        Ok(web) => web.packs().clone(),
        Err(_) => PackModel::find_all_translated(&ctx.db, &lang).await?.into(),
    };
    // The database holds image keys; the studio needs URLs.
    let packs: Vec<_> = packs
        .into_inner()
        .into_iter()
        .map(|pack| pack.with_image_urls())
        .collect();
    format::json(packs)
}

#[derive(Deserialize)]
struct PackGenParams {
    pack_pid: Uuid,
    model_pid: Option<Uuid>,
    #[serde(default)]
    image_size: ImageSize,
}

#[debug_handler]
async fn packs_generate(
    auth: auth::JWT,
    State(ctx): State<AppContext>,
    Extension(fal): Extension<FalAiClient>,
    Json(params): Json<PackGenParams>,
) -> Result<Response> {
    let user_pid = UserPid::new(&auth.claims.pid);
    let (user, training_model, pack) = match params.model_pid {
        Some(model_pid) => {
            let (user, model, pack) = load_user_one_training_model_one_pack(
                &ctx.db,
                &user_pid,
                &model_pid,
                &params.pack_pid,
            )
            .await?;
            (user, Some(model), pack)
        }
        None => {
            let (user, pack) = load_user_and_one_pack(&ctx.db, &user_pid, &params.pack_pid).await?;
            (user, None, pack)
        }
    };
    let domain = PackDomain::from_model(pack, params.image_size);
    let (credits, created) =
        ImageGenerationService::generate(&ctx, &fal, domain, &user, &training_model).await?;
    PackModel::plus_used_one_pack(&ctx.db, &params.pack_pid).await?;
    let items: ImageViewList = created.into();
    format::json(Generated {
        items: items.into_inner(),
        credits: credits.into(),
    })
}

// ---------------------------------------------------------------- features

#[debug_handler]
async fn features(auth: auth::JWT, State(ctx): State<AppContext>) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let list = FeatureRequestModel::load_top_10(&ctx.db).await?;
    let votes = FeatureVoteModel::load_all_votes(&ctx.db, user.id).await?;
    format::json(FeatureViewList::convert(list, votes).0)
}

#[derive(Deserialize)]
struct NewFeature {
    title: String,
    description: String,
}

/// POST /features — the author is the logged-in user (the HTML form also sent
/// a `user_id` the server had to compare against the session).
#[debug_handler]
async fn feature_add(
    auth: auth::JWT,
    State(ctx): State<AppContext>,
    Json(body): Json<NewFeature>,
) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let params = FeatureParams {
        user_id: user.id,
        title: body.title.trim().to_string(),
        description: body.description.trim().to_string(),
    };
    if params.title.is_empty() || params.description.is_empty() {
        return Err(bad_request("Title and description are required"));
    }
    params.validate()?;
    let mut item = FeatureRequestActiveModel {
        ..Default::default()
    };
    params.update(&mut item);
    let saved = item.insert(&ctx.db).await?;
    format::json(FeatureView::process_one(&saved, false))
}

#[debug_handler]
async fn feature_vote(
    auth: auth::JWT,
    Path(id): Path<i32>,
    State(ctx): State<AppContext>,
) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let (feature, voted) =
        FeatureRequestActiveModel::toggle_vote_count(&ctx.db, user.id, id).await?;
    format::json(FeatureView::process_one(&feature, voted))
}

// ------------------------------------------------------------------ orders

#[debug_handler]
async fn orders(auth: auth::JWT, State(ctx): State<AppContext>) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    let list = TransactionModel::find_all_user_txn(&ctx.db, user.id).await?;
    let plans: HashMap<i32, PlanModel> = PlanModel::find_all(&ctx.db)
        .await?
        .0
        .into_iter()
        .map(|p| (p.id, p))
        .collect();
    format::json(TransactionViewList::from_model(list, plans))
}

// --------------------------------------------------------- account/password

/// POST /auth/password-change — 204 on success, 400 with a message otherwise.
/// (The HTML endpoint answered 200 with an error message in the markup.)
#[debug_handler]
async fn password_change(
    auth: auth::JWT,
    State(ctx): State<AppContext>,
    Json(params): Json<PasswordChangeParams>,
) -> Result<Response> {
    if params.password.is_empty() {
        return Err(bad_request("The new password cannot be empty"));
    }
    if params.validate().is_err() {
        return Err(bad_request("Passwords do not match"));
    }
    let user = current_user(&ctx, &auth).await?;
    if !user.verify_password(&params.current_password) {
        return Err(bad_request("The current password is incorrect"));
    }
    user.into_active_model()
        .reset_password(&ctx.db, &params.password)
        .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Deserialize)]
struct DeleteAccount {
    /// The user must type their email address to confirm.
    email: String,
}

/// DELETE /account — anonymize the user and purge their content
/// (see `AccountDeletionService`), then clear the auth cookie.
#[debug_handler]
async fn account_delete(
    auth: auth::JWT,
    State(ctx): State<AppContext>,
    Extension(s3): Extension<AwsS3>,
    Json(body): Json<DeleteAccount>,
) -> Result<Response> {
    let user = current_user(&ctx, &auth).await?;
    if !body.email.trim().eq_ignore_ascii_case(user.email.trim()) {
        return Err(bad_request("The email address does not match this account"));
    }
    AccountDeletionService::delete(&ctx, &s3, user).await?;
    let cookie = AppCookie::logout_cookie().to_string();
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_list_reads_comma_separated_ids() {
        let ids: Vec<i32> = parse_list("1, 2,,3").unwrap();
        assert_eq!(ids, vec![1, 2, 3]);
        let empty: Vec<i32> = parse_list("").unwrap();
        assert!(empty.is_empty());
    }

    #[test]
    fn parse_list_rejects_garbage_and_oversized_lists() {
        assert!(parse_list::<Uuid>("not-a-uuid").is_err());
        let too_many = vec!["1"; MAX_STATUS_IDS + 1].join(",");
        assert!(parse_list::<i32>(&too_many).is_err());
    }
}
