use derive_more::Constructor;
use loco_rs::app::AppContext;
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{rng, Rng};
use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use strum::IntoEnumIterator;
use tokio::join;

use crate::controllers::auth::AuthError;
use crate::controllers::dashboard::routes::DashboardRoutes;
use crate::controllers::dashboard::CurrentPage;
use crate::controllers::home::{load_packs_translated, load_pricing_translated};
use crate::controllers::other::routes::OtherRoutes;
use crate::controllers::packs::routes::PackRoutes;
use crate::controllers::payment::StripeWebOptions;
use crate::controllers::settings::routes::SettingRoutes;
use crate::controllers::starter::routes::StarterRoutes;
use crate::controllers::video::routes::VideoRoutes;
use crate::controllers::{
    auth::routes::AuthRoutes, features::routes::FeatureRoutes, home::routes::HomeRoutes,
    images::routes::ImageRoutes, oauth2::routes::OAuth2Routes, payment::routes::PaymentRoutes,
    policy::routes::PolicyRoutes, training_models::routes::TrainingModelRoutes,
};
use crate::domain::features::{FeatureView, FeatureViewList};
use crate::domain::local_web_images::LocalWebImages;
use crate::domain::settings::Settings;
use crate::middleware::cookie::CookieConsent;
use crate::models::_entities::sea_orm_active_enums::ImageSize;
use crate::models::_entities::sea_orm_active_enums::Language;
use crate::models::_entities::sea_orm_active_enums::{BasedOn, Emotion, Ethnicity, EyeColor, Sex};
use crate::models::users::{LoginParams, RegisterParams};
use crate::models::PlanModel;
use crate::service::fal_ai::fal_client::FalAiImageModel;
use crate::service::redis::redis::RedisCacheDriver;
use crate::views::auth::{UserCreditsView, UserView};
use crate::views::dashboard::TransactionViewList;
use crate::views::images::{ImageView, ImageViewList};
use crate::views::packs::{PackView, PackViewList};
use crate::views::payment::{PricingView, PricingViewList};
use crate::views::settings::UserSettingsView;
use crate::views::training_models::{TrainingModelView, TrainingModelViewList};
use crate::views::videos::{VideoView, VideoViewList};

#[derive(Debug, Serialize, Deserialize, Constructor, Clone)]
pub struct WebsiteRoutes {
    pub auth_routes: AuthRoutes,
    pub dashboard_routes: DashboardRoutes,
    pub feature_routes: FeatureRoutes,
    pub home: HomeRoutes,
    pub image: ImageRoutes,
    pub oauth2: OAuth2Routes,
    pub payment: PaymentRoutes,
    pub policy: PolicyRoutes,
    pub training_models: TrainingModelRoutes,
    pub settings: SettingRoutes,
    pub packs_routes: PackRoutes,
    pub starter_routes: StarterRoutes,
    pub other_routes: OtherRoutes,
    pub video: VideoRoutes,
}
impl WebsiteRoutes {
    pub fn init() -> Self {
        Self {
            auth_routes: AuthRoutes::init(),
            dashboard_routes: DashboardRoutes::init(),
            feature_routes: FeatureRoutes::init(),
            home: HomeRoutes::init(),
            image: ImageRoutes::init(),
            oauth2: OAuth2Routes::init(),
            payment: PaymentRoutes::init(),
            policy: PolicyRoutes::init(),
            training_models: TrainingModelRoutes::init(),
            settings: SettingRoutes::init(),
            packs_routes: PackRoutes::init(),
            starter_routes: StarterRoutes::init(),
            other_routes: OtherRoutes::init(),
            video: VideoRoutes::init(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct GoogleAnalytics {
    pub google_client_id: String,
    pub google_analytics_id: Option<String>,
    pub google_analytics_secret: Option<String>,
}
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct MetaPixel {
    pub meta_pixel_id: Option<i64>,
    pub meta_pixel_secret: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Constructor, Default)]
pub struct WebsiteBasicInfo {
    pub name: String,
    pub site: String,
    pub site_domain: String,
    pub from_email: String,
    pub google: GoogleAnalytics,
    pub meta_pixel: MetaPixel,
}
impl WebsiteBasicInfo {
    pub fn from_mail(&self) -> String {
        format!("{} <{}@{}>", self.name, self.from_email, self.site_domain)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Constructor, Default)]
pub struct WebsiteFormFields {
    pub image_sizes: Vec<(ImageSize, String)>,
    pub languages: Vec<Language>,
    pub create_model: CreateModel,
    pub quality_model: Vec<(String, String)>,
}
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct HomeStatsView {
    pub creators_count: String,
    pub creators_count_str: String,
    pub photo_generated_count: String,
    pub packs_count: String,
    pub replica_count: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HomeStats {
    pub creators_count: u64,
    pub photo_generated_count: f64,
    pub packs_count: f64,
    pub replica_count: f64,
}
impl HomeStats {
    pub fn new(_cache: &RedisCacheDriver) -> Self {
        Self::default()
    }
    pub fn web_ready(self) -> HomeStatsView {
        let creators_count = self.creators_count / 1_000;
        let photo_generated_count = self.photo_generated_count / 1_000_000.0;
        let packs_count = self.packs_count / 1_000.0;
        let replica_count = self.replica_count / 1_000.0;
        HomeStatsView {
            creators_count: Self::add_dot_separators(&self.creators_count.to_string()),
            creators_count_str: format!("{}K+", creators_count),
            photo_generated_count: format!("{}M+", photo_generated_count),
            packs_count: format!("{}K+", packs_count),
            replica_count: format!("{}K+", replica_count),
        }
    }
    fn add_dot_separators(s: &str) -> String {
        let mut result = String::new();
        let mut count = 0;

        // Iterate from right to left
        for c in s.chars().rev() {
            if count != 0 && count % 3 == 0 {
                result.push('.');
            }
            result.push(c);
            count += 1;
        }

        // Reverse back to original order
        result.chars().rev().collect()
    }
}
impl Default for HomeStats {
    fn default() -> Self {
        Self {
            creators_count: 100_000,
            photo_generated_count: 2_800_000.0,
            packs_count: 68_200.0,
            replica_count: 88_800.0,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Constructor, Default)]
pub struct WebsiteHome {
    pub pricing: PricingViewList,
    pub reviews: Vec<HomeReview>,
    pub stats: HomeStatsView,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct CreateModel {
    type_model: Vec<BasedOn>,
    ethnicity: Vec<Ethnicity>,
    eye_color: Vec<EyeColor>,
    emotion: Vec<Emotion>,
    sex: Vec<Sex>,
}
impl CreateModel {
    pub fn init() -> Self {
        Self {
            type_model: BasedOn::iter().collect(),
            sex: Sex::iter().collect(),
            ethnicity: Ethnicity::iter().collect(),
            eye_color: EyeColor::iter().collect(),
            emotion: Emotion::iter().collect(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Constructor, Clone)]
pub struct Website {
    pub website_basic_info: WebsiteBasicInfo,
    pub website_routes: WebsiteRoutes,
    pub website_fields: WebsiteFormFields,
    pub website_home: WebsiteHome,
}
impl Website {
    pub async fn init(settings: &Settings, ctx: &AppContext) -> Website {
        let pricing: PricingViewList = match PlanModel::find_all(&ctx.db).await {
            Ok(pricing) => pricing.into(),
            Err(e) => {
                tracing::error!("Failed to load pricing: {}", e);
                std::process::exit(1);
            }
        };
        Website {
            website_basic_info: settings.website.clone(),
            website_routes: WebsiteRoutes::init(),
            website_fields: WebsiteFormFields {
                image_sizes: ImageSize::iter()
                    .map(|s| (s.clone(), s.to_string()))
                    .collect::<Vec<_>>(),
                languages: Language::iter().collect(),
                create_model: CreateModel::init(),
                quality_model: FalAiImageModel::to_fields(),
            },
            website_home: WebsiteHome {
                pricing,
                reviews: HomeReview::reviews(),
                stats: HomeStats::default().web_ready(),
            },
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Constructor, Clone)]
pub struct WebGallery {
    images_r0: Vec<String>,
    images_r1: Vec<String>,
    images_r2: Vec<String>,
    images_r3: Vec<String>,
    images_r4: Vec<String>,
}
impl WebGallery {
    const ROW_LEN: usize = 6;

    /// Lays `images` out as 5 rows of 6, repeating them when there are fewer
    /// than 30 and leaving out the rest when there are more. No images gives
    /// empty rows, never a panic.
    pub fn from_images(images: &[String]) -> Self {
        let mut tiles = images.iter().cycle().take(5 * Self::ROW_LEN).cloned();
        let mut row = || tiles.by_ref().take(Self::ROW_LEN).collect::<Vec<_>>();
        Self::new(row(), row(), row(), row(), row())
    }
}

#[derive(Debug, Serialize, Deserialize, Constructor, Clone)]
struct WebBeforeAfter {
    before: String,
    after: String,
}

#[derive(Debug, Serialize, Deserialize, Constructor, Clone)]
pub struct WebImages {
    hero_panel: Vec<String>,
    pub gallery: WebGallery,
    before_after: WebBeforeAfter,
    studio: String,
    pub packs: PackViewList,
    creators: Vec<String>,
    plans: PricingViewList,
    web_stats: HomeStatsView,
}
impl WebImages {
    pub fn packs(&self) -> &PackViewList {
        &self.packs
    }
    /// Builds the homepage images. The flag is `true` when packs or plans could
    /// not be loaded (database unreachable): cache that result only briefly.
    pub async fn web_images(
        db: &DatabaseConnection,
        lang: &Language,
        cache: &RedisCacheDriver,
    ) -> (WebImages, bool) {
        // Loading functions concurrently.
        let (packs_result, plans_result) = join!(
            load_packs_translated(db, lang, cache),
            load_pricing_translated(db, lang, cache)
        );
        let is_degraded = packs_result.is_err() || plans_result.is_err();

        let packs: PackViewList = match packs_result {
            Ok(packs) => packs,
            Err(e) => {
                tracing::error!("Failed to load packs: {}", e);
                PackViewList::default()
            }
        }
        .into();
        let plans = match plans_result {
            Ok(plans) => plans,
            Err(e) => {
                tracing::error!("Failed to load plans: {}", e);
                PricingViewList::default()
            }
        };

        let web_stats = HomeStats::default().web_ready();

        // The gallery shows one random image from each pack. Without pack images
        // (database unreachable or empty), it uses the repo copy of the images.
        // Everything in WebImages is a key: templates turn keys into URLs with
        // the `web_image` filter (see domain::web_images). The ThreadRng stays a
        // temporary: it is not Send, so it must not be held across the await.
        let pack_list: &Vec<PackView> = packs.as_ref();
        let mut gallery_images = one_image_per_pack(&mut rng(), pack_list);
        if gallery_images.is_empty() {
            let local = LocalWebImages::load().await;
            gallery_images = local.pick_gallery_images(&mut rng());
        }
        let gallery = WebGallery::from_images(&gallery_images);

        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/nature-hero.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/corporate-headshot.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/mma-fe.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/wife1.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/street-fighter.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/nature3.webp"),
        // ];
        // let web_images1 = vec![
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/nature2.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/packs/cosplay/f193a28b-83e3-4a1c-b13e-3637acb85c84.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/packs/sexy+halloween/e5557da7-416a-466c-a5a7-bf7232232ee3.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/cosplay1-small.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/machina2.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/cosplay2-small.webp"),
        // ];
        // let web_images2 = vec![
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/packs/cosplay/a97bb59a-be4f-4b3f-92b5-e8c25a03e361.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/machina1.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/angel.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/packs/cosplay/f193a28b-83e3-4a1c-b13e-3637acb85c84.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/emo-girl.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/blackwidow.webp"),
        // ];
        // let web_images3 = vec![
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/packs/sexy+halloween/a22ec84c-dcd7-4cbd-b872-1963aa140355.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/packs/cosplay/53d42133-d8be-47a8-863b-1a489b2a736e.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/nature1.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/dracula-wife.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/cosplay3.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/model-show.webp"),
        // ];
        // let web_images4 = vec![
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/packs/spiritual/e1ee3b51-53a0-4254-9a09-8d734ea7195a.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/easter1.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/model-makeup.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/white-dress.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/gallery/model-closeup.webp"),
        //     String::from("https://d2npyy9ae7osp9.cloudfront.net/packs/sexy+halloween/f861732f-79ed-4c0d-904d-c43b714807c8.webp"),
        // ];

        // https://replicapixel-web.s3.eu-central-1.amazonaws.com/packs/nature/1f53550f-7e56-48a4-a730-8e1319d95ab9.webp
        // https://replicapixel-web.s3.eu-central-1.amazonaws.com/packs/sexy-nurse/352c6b59-3e21-43fe-b8a7-c2c6ebcf5a33.webp

        let hero_panel = [
            "packs/sexy halloween/a22ec84c-dcd7-4cbd-b872-1963aa140355.webp",
            "packs/nature/f40a699f-8064-4015-80d2-ffb68228ac2e.webp",
            "packs/cosplay/f193a28b-83e3-4a1c-b13e-3637acb85c84.webp",
            "packs/cosplay/a97bb59a-be4f-4b3f-92b5-e8c25a03e361.webp",
            "packs/cosplay/53d42133-d8be-47a8-863b-1a489b2a736e.webp",
            "packs/sexy-valentine/fcf51df7-27d6-48ad-a34e-a96a78ddeb02.webp",
            "packs/spiritual/3b7e781a-6b40-4ef8-8d58-b52bcabddc87.webp",
        ]
        .map(String::from)
        .to_vec();

        let before_after = WebBeforeAfter::new(
            String::from("others/home-before.webp"),
            String::from("others/home-after.webp"),
        );

        let studio = String::from("others/studio.webp");

        let creators = [
            "others/got.webp",
            "others/dynasty.webp",
            "others/cosplay-widow.webp",
            "others/elf-queen.webp",
            "others/dynasty2.webp",
            "others/cosplay-lara.webp",
        ]
        .map(String::from)
        .to_vec();

        let web_images = WebImages::new(
            hero_panel,
            gallery,
            before_after,
            studio,
            packs,
            creators,
            plans,
            web_stats,
        );
        (web_images, is_degraded)
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct HomeReview {
    pub id: i32,
    pub text: String,
    pub name: String,
    pub job_title: String,
    pub rating: Vec<u8>,
    pub image_url: String,
    pub is_big: bool,
}
impl HomeReview {
    pub fn reviews() -> Vec<HomeReview> {
        let list = vec![
    HomeReview {
        id: 1,
        text: "This AI has completely transformed my workflow for social media visuals! I can generate eye-catching, unique images in minutes instead of hours searching stock photos.".to_owned(),
        name: "Alisha Khan".to_owned(),
        job_title: "Digital Marketing Lead".to_owned(),
        rating: vec![1; 5], // 5 stars
        image_url: "https://img.daisyui.com/images/profile/demo/spiderperson@192.webp".to_owned(),
        is_big: false,
    },
    HomeReview {
        id: 2,
        text: "As a blogger, coming up with fresh featured images was a constant struggle. Now, I just describe my article's theme, and the AI delivers stunning, relevant artwork. My readers love it!".to_owned(),
        name: "Ben Carter".to_owned(),
        job_title: "Indie Content Creator".to_owned(),
        rating: vec![1; 5], // 5 stars
        image_url: "https://img.daisyui.com/images/profile/demo/spiderperson@192.webp".to_owned(),
        is_big: false,
    },
    HomeReview {
        id: 3,
        text: "Great for brainstorming and rapid prototyping visual concepts for my clients. While I still do final touches, it saves hours on initial ideation and mood boarding. The variety is impressive.".to_owned(),
        name: "Chloe Davis".to_owned(),
        job_title: "Freelance Graphic Designer".to_owned(),
        rating: vec![1; 4], // 4 stars
        image_url: "https://img.daisyui.com/images/profile/demo/spiderperson@192.webp".to_owned(),
        is_big: false,
    },
    HomeReview {
        id: 4,
        text: "Our startup needed professional-looking ad creatives and website banners on a tight budget. This AI tool is a game-changer, allowing us to produce high-quality assets without hiring an expensive agency.".to_owned(),
        name: "Marcus Reid".to_owned(),
        job_title: "Founder, EcoBloom Solutions".to_owned(),
        rating: vec![1; 5], // 5 stars
        image_url: "https://img.daisyui.com/images/profile/demo/spiderperson@192.webp".to_owned(),
        is_big: false,
    },
    HomeReview {
        id: 5,
        text: "Incredibly intuitive! I'm not a designer, but I can create stunning images for presentations, social posts, and even personal art projects. The range of styles and prompt flexibility is amazing.".to_owned(),
        name: "Olivia Chen".to_owned(),
        job_title: "Educator & Hobbyist Artist".to_owned(),
        rating: vec![1; 4], // 4 stars
        image_url: "https://img.daisyui.com/images/profile/demo/spiderperson@192.webp".to_owned(),
        is_big: false,
    },
    HomeReview {
        id: 6,
        text: "The image generation is top-notch. The content suggestions for captions and short descriptions are a good starting point, helping me get past writer's block quickly for my e-commerce product listings.".to_owned(),
        name: "Samuel Green".to_owned(),
        job_title: "E-commerce Manager".to_owned(),
        rating: vec![1; 5], // 5 stars
        image_url: "https://img.daisyui.com/images/profile/demo/spiderperson@192.webp".to_owned(),
        is_big: false,
    },
    // // Adding a couple more for variety
    // HomeReview {
    //     id: 7,
    //     text: "I use this AI to generate unique textures and patterns for my 3D models and game assets. It's a fantastic tool for adding detail and originality that would take ages to create manually.".to_owned(),
    //     name: "Kevin Park".to_owned(),
    //     job_title: "Indie Game Developer".to_owned(),
    //     rating: vec![1; 5], // 5 stars
    //     image_url: "https://img.daisyui.com/images/profile/demo/spiderperson@192.webp".to_owned(),
    //     is_big: true,
    // },
    // HomeReview {
    //     id: 8,
    //     text: "This AI is an incredible playground for creativity! I'm constantly amazed by the novel concepts and artistic styles I can explore. It's like having an artistic co-pilot that pushes my boundaries.".to_owned(),
    //     name: "Isabelle Moreau".to_owned(),
    //     job_title: "Concept Artist".to_owned(),
    //     rating: vec![1; 5], // 5 stars
    //     image_url: "https://img.daisyui.com/images/profile/demo/spiderperson@192.webp".to_owned(),
    //     is_big: false,
    // },
];
        list
    }
}

/// One random image from each pack that has images, in random order. Packs
/// without images are skipped instead of panicking.
fn one_image_per_pack<R: Rng + ?Sized>(rng: &mut R, packs: &[PackView]) -> Vec<String> {
    let mut images: Vec<String> = packs
        .iter()
        .filter_map(|pack| pack.images.as_deref()?.choose(rng).cloned())
        .collect();
    images.shuffle(rng);
    images
}

#[derive(Serialize, Default)]
pub struct MarketingPurchase {
    pub value: String,
    pub currency: String,
}

#[derive(Serialize, Default)]
#[must_use]
pub struct WebsiteOptions<'a> {
    pub website: Option<&'a Website>,
    pub web_gallery: Option<&'a WebGallery>,
    pub web_images: Option<&'a WebImages>,
    pub web_stats: Option<&'a HomeStatsView>,
    pub language: Language,
    pub cc_cookie: Option<&'a CookieConsent>,
    pub current_page: Option<CurrentPage>,
    pub user: Option<UserView>,
    pub user_credits: Option<UserCreditsView>,
    pub orders: Option<&'a TransactionViewList>,
    pub plan: Option<&'a PricingView>,
    pub plans: Option<HashMap<i32, PlanModel>>,
    pub feature: Option<&'a FeatureView>,
    pub features: Option<&'a FeatureViewList>,
    pub user_settings: Option<UserSettingsView>,
    pub training_model: Option<TrainingModelView>,
    pub training_models: Option<TrainingModelViewList>,
    pub pack: Option<PackView>,
    pub packs: Option<&'a PackViewList>,
    pub pack_images: Option<WebGallery>,
    pub image: Option<&'a ImageView>,
    pub images: Option<&'a ImageViewList>,
    pub video: Option<&'a VideoView>,
    pub videos: Option<&'a VideoViewList>,
    pub link: Option<&'a str>,
    pub message: Option<&'a str>,
    pub register: Option<&'a RegisterParams>,
    pub login: Option<&'a LoginParams>,
    pub auth_error: Option<&'a AuthError>,
    pub stripe_options: Option<&'a StripeWebOptions>,
    pub marketing_purchase: Option<MarketingPurchase>,
    pub is_marketing_initiate_checkout: bool,
    pub is_marketing_purchase: bool,
    pub is_logged_in: bool,
    pub is_ott: bool,
    pub is_home: bool,
    pub is_initial_load: bool,
    pub is_pack_partial: bool,
    pub is_pack: bool,
    pub is_deleted: bool,
    pub is_favorite: bool,
    pub is_image_gen: bool,
    pub is_infinite: bool,
    pub is_oob_credits: bool,
    pub is_other: bool,
    pub is_production: bool,
}

impl<'a> WebsiteOptions<'a> {
    /// Creates a new, empty set of options to begin a builder chain.
    /// This is an alias for `WebsiteOptions::default()`.
    pub fn new() -> Self {
        Self {
            is_production: !cfg!(debug_assertions),
            ..Self::default()
        }
    }
    /// Sets the options required for a full-page layout.
    pub fn website(self, website: &'a Website) -> Self {
        Self {
            website: Some(website),
            web_stats: Some(&website.website_home.stats),
            ..self
        }
    }
    // Sets the web gallery.
    pub fn web_gallery(self, web_gallery: &'a WebGallery) -> Self {
        Self {
            web_gallery: Some(web_gallery),
            ..self
        }
    }
    // Sets the web images.
    pub fn web_images(self, web_images: &'a WebImages) -> Self {
        Self {
            web_images: Some(web_images),
            ..self
        }
    }
    // Sets the web stats.
    pub fn web_stats(self, web_stats: &'a HomeStatsView) -> Self {
        Self {
            web_stats: Some(web_stats),
            ..self
        }
    }
    /// Sets the options required for a full-page layout.
    pub fn language(self, language: &'a Language) -> Self {
        Self {
            language: language.clone(),
            ..self
        }
    }
    /// Sets the concent of cookies.
    pub fn cc_cookie(self, cc_cookie: &'a CookieConsent) -> Self {
        Self {
            cc_cookie: Some(cc_cookie),
            ..self
        }
    }
    /// Sets the authenticated user.
    pub fn user(self, user: UserView) -> Self {
        Self {
            user: Some(user),
            ..self
        }
    }
    /// Sets the authenticated user.
    pub fn set_user(self, user: Option<UserView>) -> Self {
        Self { user, ..self }
    }
    /// Sets the user's credits.
    pub fn user_credits(self, user_credits: UserCreditsView) -> Self {
        Self {
            user_credits: Some(user_credits),
            ..self
        }
    }
    /// Sets the user's orders.
    pub fn orders(self, orders: &'a TransactionViewList) -> Self {
        Self {
            orders: Some(orders),
            ..self
        }
    }
    // Sets the current page.
    pub fn current_page(self, current_page: CurrentPage) -> Self {
        Self {
            current_page: Some(current_page),
            ..self
        }
    }
    // Sets the features.
    pub fn feature(self, feature: &'a FeatureView) -> Self {
        Self {
            feature: Some(feature),
            ..self
        }
    }
    // Sets the features.
    pub fn features(self, features: &'a FeatureViewList) -> Self {
        Self {
            features: Some(features),
            ..self
        }
    }
    // Sets the settings.
    pub fn user_settings(self, settings: UserSettingsView) -> Self {
        Self {
            user_settings: Some(settings),
            ..self
        }
    }
    // Sets a training model.
    pub fn training_model(self, training_model: TrainingModelView) -> Self {
        Self {
            training_model: Some(training_model),
            ..self
        }
    }
    // Sets the training models.
    pub fn training_models(self, training_models: TrainingModelViewList) -> Self {
        Self {
            training_models: Some(training_models),
            ..self
        }
    }
    // Sets one pack.
    pub fn pack(self, pack: PackView) -> Self {
        Self {
            pack: Some(pack),
            ..self
        }
    }
    pub fn set_pack(self, pack: Option<PackView>) -> Self {
        Self { pack, ..self }
    }
    // Sets the packs.
    pub fn packs(self, packs: &'a PackViewList) -> Self {
        Self {
            packs: Some(packs),
            ..self
        }
    }
    // Sets the packs.
    pub fn pack_images(self, packs: WebGallery) -> Self {
        Self {
            pack_images: Some(packs),
            ..self
        }
    }
    // Sets the plan.
    pub fn plan(self, plan: &'a PricingView) -> Self {
        Self {
            plan: Some(plan),
            ..self
        }
    }
    // Sets the images.
    pub fn image(self, image: &'a ImageView) -> Self {
        Self {
            image: Some(image),
            ..self
        }
    }
    // Sets the images.
    pub fn images(self, images: &'a ImageViewList) -> Self {
        Self {
            images: Some(images),
            ..self
        }
    }
    // Sets the images.
    pub fn video(self, video: &'a VideoView) -> Self {
        Self {
            video: Some(video),
            ..self
        }
    }
    // Sets the images.
    pub fn videos(self, video_list: &'a VideoViewList) -> Self {
        Self {
            videos: Some(video_list),
            ..self
        }
    }
    // Sets the link.
    pub fn link(self, link: &'a str) -> Self {
        Self {
            link: Some(link),
            ..self
        }
    }
    pub fn marketing_purchase(self, value: f64) -> Self {
        Self {
            marketing_purchase: Some(MarketingPurchase {
                value: value.to_string(),
                currency: "USD".to_string(),
            }),
            ..self
        }
    }
    // Sets the message.
    pub fn message(self, message: &'a str) -> Self {
        Self {
            message: Some(message),
            ..self
        }
    }
    // Sets the register params.
    pub fn register(self, register: &'a RegisterParams) -> Self {
        Self {
            register: Some(register),
            ..self
        }
    }
    // Sets the register params.
    pub fn login(self, login: &'a LoginParams) -> Self {
        Self {
            login: Some(login),
            ..self
        }
    }
    // Sets the auth error.
    pub fn auth_error(self, auth_error: &'a AuthError) -> Self {
        Self {
            auth_error: Some(auth_error),
            ..self
        }
    }
    // Sets the stripe options.
    pub fn stripe_options(self, stripe_options: &'a StripeWebOptions) -> Self {
        Self {
            stripe_options: Some(stripe_options),
            ..self
        }
    }
    // Sets the bool for is_logged_in.
    pub fn is_logged_in(self) -> Self {
        Self {
            is_logged_in: true,
            ..self
        }
    }
    // Sets the bool for is_home.
    pub fn is_home(self) -> Self {
        Self {
            is_home: true,
            ..self
        }
    }
    // Sets the bool for is_deleted.
    pub fn is_deleted(self) -> Self {
        Self {
            is_deleted: true,
            ..self
        }
    }
    // Sets the bool for is_favorite.
    pub fn is_favorite(self) -> Self {
        Self {
            is_favorite: true,
            ..self
        }
    }
    // Sets the bool for is_initial_load.
    pub fn is_initial_load(self) -> Self {
        Self {
            is_initial_load: true,
            ..self
        }
    }
    // Sets the bool for is_image_gen.
    pub fn is_image_gen(self) -> Self {
        Self {
            is_image_gen: true,
            ..self
        }
    }
    // Sets the bool for is_pack_partial.
    pub fn is_pack_partial(self) -> Self {
        Self {
            is_pack_partial: true,
            ..self
        }
    }
    // Sets the bool for is_pack.
    pub fn is_pack(self) -> Self {
        Self {
            is_pack: true,
            ..self
        }
    }
    // Sets the bool for google ott.
    pub fn is_ott(self) -> Self {
        Self {
            is_ott: true,
            ..self
        }
    }
    // Sets the bool for is_other.
    pub fn is_other(self) -> Self {
        Self {
            is_other: true,
            ..self
        }
    }
    // Sets the bool for is_production.
    pub fn is_production(self) -> Self {
        Self {
            is_production: !cfg!(debug_assertions),
            ..self
        }
    }
    // Sets the bool for is_logged_in.
    pub fn is_marketing_initiate_checkout(self) -> Self {
        Self {
            is_marketing_initiate_checkout: true,
            ..self
        }
    }
    // Sets the bool for is_logged_in.
    pub fn is_marketing_purchase(self) -> Self {
        Self {
            is_marketing_purchase: true,
            ..self
        }
    }
    // Sets the bool for is_logged_in.
    pub fn is_oob_credits(self) -> Self {
        Self {
            is_oob_credits: true,
            ..self
        }
    }
    // Sets the bool for is_logged_in.
    pub fn is_infinite(self) -> Self {
        Self {
            is_infinite: true,
            ..self
        }
    }
    // Returns the built struct.
    pub fn build(self) -> Self {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(count: usize) -> Vec<String> {
        (0..count).map(|i| format!("img{i}")).collect()
    }

    fn pack(images: Option<Vec<&str>>) -> PackView {
        let images = images.map(|list| list.into_iter().map(String::from).collect());
        PackView::new(
            0,
            uuid::Uuid::nil(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            0,
            0,
            String::new(),
            0,
            false,
            images,
            None,
        )
    }

    #[test]
    fn gallery_repeats_few_images_to_fill_every_row() {
        let gallery = WebGallery::from_images(&urls(2));
        let rows = [
            &gallery.images_r0,
            &gallery.images_r1,
            &gallery.images_r2,
            &gallery.images_r3,
            &gallery.images_r4,
        ];
        for row in rows {
            assert_eq!(row, &vec!["img0", "img1", "img0", "img1", "img0", "img1"]);
        }
    }

    #[test]
    fn gallery_keeps_the_first_thirty_images() {
        let gallery = WebGallery::from_images(&urls(40));
        assert_eq!(gallery.images_r0, urls(40)[0..6].to_vec());
        assert_eq!(gallery.images_r4, urls(40)[24..30].to_vec());
    }

    #[test]
    fn gallery_without_images_has_empty_rows() {
        let gallery = WebGallery::from_images(&[]);
        assert!(gallery.images_r0.is_empty() && gallery.images_r4.is_empty());
    }

    #[test]
    fn one_image_per_pack_skips_packs_without_images() {
        let packs = [
            pack(Some(vec!["a1", "a2"])),
            pack(None),
            pack(Some(vec![])),
            pack(Some(vec!["c1"])),
        ];
        let picked = one_image_per_pack(&mut rng(), &packs);
        assert_eq!(picked.len(), 2, "{picked:?}");
        assert_eq!(picked.iter().filter(|url| url.starts_with('a')).count(), 1);
        assert!(picked.contains(&"c1".to_string()));
    }

    #[test]
    fn pack_page_gallery_does_not_panic_on_odd_image_counts() {
        assert!(pack(None).create_item_groups().images_r0.is_empty());
        assert_eq!(
            pack(Some(vec!["only"])).create_item_groups().images_r4,
            vec!["only"; 6]
        );
        let many: Vec<String> = urls(31);
        let big = pack(Some(many.iter().map(String::as_str).collect()));
        assert_eq!(
            big.create_item_groups().images_r4,
            urls(31)[24..30].to_vec()
        );
    }
}
