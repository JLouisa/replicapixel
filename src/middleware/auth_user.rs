//! The logged-in user, for the website's pages.

use axum::{
    extract::{FromRef, FromRequestParts},
    http::request::Parts,
    response::{IntoResponse, Redirect, Response},
};
use loco_rs::{app::AppContext, prelude::auth};

use crate::{
    controllers::auth::{routes::Auth as AuthRoutes, HxRedirect},
    models::users::UserPid,
};

/// The pid of the logged-in user, from their login (JWT). A request without
/// a valid login is answered with a redirect to the login page:
/// `HX-Redirect` for an htmx request (a plain redirect would be swapped into
/// the page), a normal redirect otherwise.
pub struct CurrentUser(pub UserPid);

impl<S> FromRequestParts<S> for CurrentUser
where
    AppContext: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match auth::JWT::from_request_parts(parts, state).await {
            Ok(jwt) => Ok(Self(UserPid::new(&jwt.claims.pid))),
            Err(_) if parts.headers.contains_key("HX-Request") => {
                Err(HxRedirect::login().into_response())
            }
            Err(_) => Err(Redirect::to(AuthRoutes::LOGIN).into_response()),
        }
    }
}
