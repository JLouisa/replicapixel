#![allow(clippy::missing_errors_doc)]
#![allow(clippy::unnecessary_struct_initialization)]
#![allow(clippy::unused_async)]
use crate::domain::website::{Website, WebsiteOptions};
use crate::middleware::i18nv2::LangEngine;
use crate::views;
use axum::{debug_handler, Extension};
use loco_rs::prelude::*;

pub mod routes {
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Serialize, Deserialize, Clone)]
    pub struct OtherRoutes {
        pub documentation: String,
        pub support: String,
    }
    impl OtherRoutes {
        pub fn init() -> Self {
            Self {
                documentation: String::from(Other::DOCUMENTATION),
                support: String::from(Other::SUPPORT),
            }
        }
    }

    #[derive(Clone, Debug, Serialize)]
    pub struct Other;
    impl Other {
        pub const DOCUMENTATION: &'static str = "/documentation";
        pub const SUPPORT: &'static str = "/support";
    }
}

pub fn routes() -> Routes {
    Routes::new()
        .add(routes::Other::DOCUMENTATION, get(documentation))
        .add(routes::Other::SUPPORT, get(support))
        .add("/hello", get(hello))
}

#[debug_handler]
pub async fn hello(LangEngine(lang): LangEngine) -> impl IntoResponse {
    format!("Hello! The detected language is: {}", lang)
}

#[debug_handler]
pub async fn documentation(
    Extension(website): Extension<Website>,
    ViewEngine(v): ViewEngine<TeraView>,
    LangEngine(lang): LangEngine,
) -> Result<impl IntoResponse> {
    let website_options: WebsiteOptions = WebsiteOptions::new()
        .website(&website)
        .language(&lang)
        .is_other()
        .build();
    views::other::documentation(v, &website_options)
}

/// How to reach support: the `support_email` from the settings.
#[debug_handler]
pub async fn support(
    Extension(website): Extension<Website>,
    ViewEngine(v): ViewEngine<TeraView>,
    LangEngine(lang): LangEngine,
) -> Result<impl IntoResponse> {
    let website_options: WebsiteOptions = WebsiteOptions::new()
        .website(&website)
        .language(&lang)
        .is_other()
        .build();
    views::other::support(v, &website_options)
}
