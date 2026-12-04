use crate::domain::cookie::UserCookieTrait;
use crate::models::users::RegisterParams;
use crate::models::UserModel;
use crate::service::stripe::stripe::StripeClient;
use crate::views;
use loco_rs::controller::ErrorDetail;
use loco_rs::prelude::*;
use std::fmt::Debug;

use loco_oauth2::models::oauth2_sessions::OAuth2SessionsTrait;

use axum::extract::Query;
use axum::response::{IntoResponse, Redirect};
use axum::Extension;
use axum::{debug_handler, http::StatusCode, Json};
use axum_extra::extract::cookie::CookieJar;
use axum_session::{DatabasePool, Session, SessionNullPool};

use serde::de::DeserializeOwned;
use serde::Deserialize;

use super::dashboard::routes::Dashboard;
use crate::domain::website::{Website, WebsiteOptions};
use crate::models::{o_auth2_sessions, users, users::OAuth2UserProfile};
use google_oauth::AsyncClient;
use loco_oauth2::controllers::oauth2::{
    callback_jwt as callback_jwt_google, get_authorization_url, google_authorization_url,
    AuthParams,
};
use loco_oauth2::OAuth2ClientStore;

pub mod routes {
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Serialize, Deserialize, Clone)]
    pub struct OAuth2Routes {
        pub base: String,
        pub google: String,
        pub google_ott: String,
        pub github: String,
    }
    impl OAuth2Routes {
        pub fn init() -> Self {
            Self {
                base: String::from(OAuth2::BASE),
                google: format!("{}{}", OAuth2::BASE, OAuth2::GOOGLE),
                google_ott: format!("{}{}", OAuth2::BASE, OAuth2::GOOGLE_OTT),
                github: format!("{}{}", OAuth2::BASE, OAuth2::GITHUB),
            }
        }
    }

    #[derive(Clone, Debug, Serialize)]
    pub struct OAuth2;
    impl OAuth2 {
        pub const BASE: &'static str = "/api/oauth2";
        pub const GOOGLE: &'static str = "/google";
        pub const GOOGLE_CALLBACK_JWT: &'static str = "/google/callback/jwt";
        pub const GOOGLE_OTT: &'static str = "/google-ott";
        pub const GITHUB: &'static str = "/github";
        pub const GITHUB_CALLBACK_JWT: &'static str = "/github/callback/jwt";
    }
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix(routes::OAuth2::BASE)
        .add(
            routes::OAuth2::GOOGLE,
            get(google_authorization_url::<SessionNullPool>),
        )
        .add(
            routes::OAuth2::GOOGLE_CALLBACK_JWT,
            get(google_callback_jwt::<
                OAuth2UserProfile,
                users::Model,
                o_auth2_sessions::Model,
                SessionNullPool,
            >),
        )
        .add(routes::OAuth2::GOOGLE_OTT, post(google_ott))
        .add(
            routes::OAuth2::GITHUB,
            get(github_authorization_url::<SessionNullPool>),
        )
}

#[derive(Debug, Deserialize)]
pub struct GoogleTokenPayload {
    token: String,
}

#[debug_handler]
async fn google_ott(
    State(ctx): State<AppContext>,
    Extension(website): Extension<Website>,
    Extension(stripe_client): Extension<StripeClient>,
    ViewEngine(v): ViewEngine<TeraView>,
    Json(token_payload_req): Json<GoogleTokenPayload>,
) -> Result<impl IntoResponse> {
    let google_client_id = website
        .website_basic_info
        .google
        .google_client_id
        .to_owned();
    let client = AsyncClient::new(google_client_id);
    let google_user_data = client
        .validate_id_token(token_payload_req.token)
        .await
        .map_err(|e| {
            loco_rs::Error::CustomError(
                StatusCode::UNAUTHORIZED,
                ErrorDetail::new("Token Error", &e.to_string()),
            )
        })?;

    let register = RegisterParams::create_with_ott(google_user_data)?;
    let user = UserModel::upsert_with_ott(&ctx.db, &register, &stripe_client).await?;

    let cookie = user.create_cookie(&ctx)?;
    let cookie_jar = CookieJar::new().add(cookie);

    let website_options = WebsiteOptions::new()
        .website(&website)
        .user(user.into())
        .is_ott();
    let view_response = views::home::google_ott(&v, &website_options)?;

    Ok((cookie_jar, view_response))
}

pub async fn google_callback_jwt<
    T: DeserializeOwned + Send,
    U: UserCookieTrait<T>,
    V: OAuth2SessionsTrait<U>,
    W: DatabasePool + Clone + Debug + Sync + Send + 'static,
>(
    State(ctx): State<AppContext>,
    session: Session<W>,
    Query(params): Query<AuthParams>,
    Extension(stripe_client): Extension<StripeClient>,
    Extension(oauth2_store): Extension<OAuth2ClientStore>,
) -> Result<impl IntoResponse> {
    let mut client = oauth2_store
        .get_authorization_code_client("google")
        .await
        .map_err(|e| {
            tracing::error!("Error getting client: {:?}", e);
            Error::InternalServerError
        })?;
    let user = callback_jwt_google::<T, U, V, W>(&ctx, session, params, &mut client).await?;
    let user = user
        .user()
        .create_stripe_customer(&ctx.db, &stripe_client)
        .await?;
    drop(client);

    let cookie = user.create_cookie(&ctx)?;
    let cookie_jar = CookieJar::new().add(cookie);

    Ok((cookie_jar, Redirect::to(Dashboard::BASE)))
}

pub async fn github_authorization_url<T: DatabasePool + Clone + Debug + Sync + Send + 'static>(
    session: Session<T>,
    Extension(oauth2_store): Extension<OAuth2ClientStore>,
) -> Result<String> {
    let mut client = oauth2_store
        .get_authorization_code_client("github")
        .await
        .map_err(|e| {
            tracing::error!("Error getting github client: {:?}", e);
            Error::InternalServerError
        })?;
    let auth_url = get_authorization_url(session, &mut client).await;
    dbg!(&auth_url);
    drop(client);
    Ok(auth_url)
}

// pub async fn github_callback_jwt<
//     T: DeserializeOwned + Send,
//     U: OAuth2UserTrait<T> + ModelTrait,
//     V: OAuth2SessionsTrait<U>,
//     W: DatabasePool + Clone + Debug + Sync + Send + 'static,
// >(
//     State(ctx): State<AppContext>,
//     session: Session<SessionNullPool>,
//     Query(params): Query<AuthParams2>,
//     Extension(oauth2_store): Extension<OAuth2ClientStore>,
// ) -> Result<impl IntoResponse> {
//     let mut client = oauth2_store
//         .get_authorization_code_client("github")
//         .await
//         .map_err(|e| {
//             tracing::info!("Error getting github client: {:?}", e);
//             Error::Message(e.to_string())
//         })?;

//     let jwt_secret = ctx.config.get_jwt_config()?;

//     let user = callback_jwt_github::<T, U, V, W>(&ctx, session, params, &mut client).await?;

//     drop(client);

//     Ok(response)
// }

//     Ok(user)
// }

// use std::{collections::HashMap, time::Instant};
