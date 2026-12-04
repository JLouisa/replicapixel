use derive_more::{AsRef, Constructor};
use loco_rs::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    domain::web_images::web_image_url,
    domain::website::{WebGallery, WebsiteOptions},
    models::{
        packs::{PackModelList, PackTranslated, PackTranslatedList},
        PackModel,
    },
};

pub fn pack_infinite_loading(
    v: &impl ViewRenderer,
    website_options: &WebsiteOptions,
) -> Result<Response> {
    format::render().view(
        v,
        "dashboard/content/packs/pack_router.html",
        data!({ "options": website_options }),
    )
}

pub fn get_all_packs(
    v: impl ViewRenderer,
    website_options: &WebsiteOptions,
) -> Result<impl IntoResponse> {
    format::render().view(
        &v,
        "home/sections/partials/pack_inner_partial.html",
        data!({ "options": website_options }),
    )
}

pub fn packs(v: impl ViewRenderer, website_options: &WebsiteOptions) -> Result<impl IntoResponse> {
    format::render().view(
        &v,
        "packs/pack_base.html",
        data!({ "options": website_options }),
    )
}

pub fn packs_partial(
    v: impl ViewRenderer,
    website_options: &WebsiteOptions,
) -> Result<impl IntoResponse> {
    format::render().view(
        &v,
        "packs/pack_partial.html",
        data!({ "options": website_options }),
    )
}

#[derive(Debug, Serialize, Deserialize, Clone, Constructor)]
pub struct PackView {
    pub id: i32,
    pub pid: Uuid,
    pub title: String,
    pub title_url: String,
    pub short_description: String,
    pub full_description: String,
    pub credits: i32,
    pub num_images: i32,
    pub main_image: String,
    pub used: i32,
    pub is_popular: bool,
    pub images: Option<Vec<String>>,
    pub features: Option<Vec<String>>,
}
impl From<PackModel> for PackView {
    fn from(p: PackModel) -> Self {
        Self {
            id: p.id,
            pid: p.pid,
            title: p.title,
            title_url: p.title_url,
            short_description: p.short_description,
            full_description: p.full_description,
            credits: p.credits,
            num_images: p.num_images,
            main_image: p.main_image,
            used: p.used,
            is_popular: p.popular,
            images: p.images,
            features: p.features,
        }
    }
}
impl From<PackTranslated> for PackView {
    fn from(p: PackTranslated) -> Self {
        Self {
            id: p.id,
            pid: p.pid,
            title: p.title,
            title_url: p.title_url,
            short_description: p.short_description,
            full_description: p.full_description,
            credits: p.credits,
            num_images: p.num_images,
            main_image: p.main_image,
            used: p.used,
            is_popular: p.popular,
            images: p.images,
            features: p.features,
        }
    }
}
impl PackView {
    /// The pack's images as the 5x6 gallery grid, repeated to fill it. A pack
    /// without images gives an empty gallery.
    pub fn create_item_groups(&self) -> WebGallery {
        WebGallery::from_images(self.images.as_deref().unwrap_or_default())
    }

    /// The pack with its image keys turned into URLs from the current source,
    /// for JSON responses. Templates use the `web_image` filter instead.
    pub fn with_image_urls(mut self) -> Self {
        self.main_image = web_image_url(&self.main_image);
        for image in self.images.iter_mut().flatten() {
            *image = web_image_url(image);
        }
        self
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, AsRef, Constructor)]
pub struct PackViewList(Vec<PackView>);
impl PackViewList {
    pub fn into_inner(self) -> Vec<PackView> {
        self.0
    }
}
impl Default for PackViewList {
    fn default() -> Self {
        Self(vec![])
    }
}
impl From<PackTranslatedList> for PackViewList {
    fn from(p: PackTranslatedList) -> Self {
        Self(p.0.into_iter().map(|x| x.into()).collect())
    }
}
impl From<PackModelList> for PackViewList {
    fn from(p: PackModelList) -> Self {
        Self(p.into_inner().into_iter().map(|x| x.into()).collect())
    }
}
