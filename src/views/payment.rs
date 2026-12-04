use derive_more::Constructor;
use loco_rs::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    domain::website::WebsiteOptions,
    models::{
        PlanModel,
        _entities::sea_orm_active_enums::{Currency, PlanNames},
        plans::{PlanDomain, PlanDomainList, PlanModelList},
    },
};

pub fn payment_home_partial(
    v: impl ViewRenderer,
    website_options: &WebsiteOptions,
) -> Result<impl IntoResponse> {
    format::render().view(
        &v,
        "payment/payment_plans/payment_plan_partial.html",
        data!({ "options": website_options }),
    )
}

pub fn payment_home(
    v: impl ViewRenderer,
    website_options: &WebsiteOptions,
) -> Result<impl IntoResponse> {
    format::render().view(
        &v,
        "payment/payment_plans/payment_plan.html",
        data!({ "options": website_options }),
    )
}

pub fn prepare(
    v: impl ViewRenderer,
    website_options: &WebsiteOptions,
) -> Result<impl IntoResponse> {
    format::render().view(
        &v,
        "base_stripe.html",
        data!({ "options": website_options }),
    )
}

pub fn stripe_status(
    v: impl ViewRenderer,
    website_options: &WebsiteOptions,
) -> Result<impl IntoResponse> {
    format::render().view(
        &v,
        "payment/stripe/stripe.html",
        data!({ "options": website_options }),
    )
}

pub fn stripe_status_partials(
    v: impl ViewRenderer,
    website_options: &WebsiteOptions,
) -> Result<impl IntoResponse> {
    format::render().view(
        &v,
        "payment/stripe/stripe_partials.html",
        data!({ "options": website_options }),
    )
}

#[derive(Debug, Serialize, Deserialize, Constructor, Clone)]
pub struct Feature(String);

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PricingView {
    pub pid: Uuid,
    pub plan_name: PlanNames,
    pub credit_amount: i32,
    pub model_amount: i32,
    pub credit_amount_plus: Option<i32>,
    pub model_amount_plus: Option<i32>,
    pub subtitle: String,
    pub price: f64,
    pub currency: Currency,
    pub features: Option<Vec<Feature>>,
    pub cta: String,
    pub is_popular: bool,
}
impl From<PlanModel> for PricingView {
    fn from(plan: PlanModel) -> Self {
        let feature = match plan.features {
            Some(f) => {
                let features: Vec<Feature> = f.iter().map(|f| Feature::new(f.to_owned())).collect();
                Some(features)
            }
            None => None,
        };
        Self {
            pid: plan.pid,
            plan_name: plan.plan_name,
            subtitle: plan.subtitle,
            credit_amount: plan.credit_amount,
            model_amount: plan.model_amount,
            credit_amount_plus: plan.credit_amount_plus,
            model_amount_plus: plan.model_amount_plus,
            currency: Currency::default(),
            price: plan.price_cents as f64 / 100.0,
            features: feature,
            cta: plan.cta,
            is_popular: plan.is_popular,
        }
    }
}
impl From<PlanDomain> for PricingView {
    fn from(plan: PlanDomain) -> Self {
        let feature = match plan.features {
            Some(f) => {
                let features: Vec<Feature> = f.iter().map(|f| Feature::new(f.to_owned())).collect();
                Some(features)
            }
            None => None,
        };
        Self {
            pid: plan.pid,
            plan_name: plan.plan_name,
            subtitle: plan.subtitle,
            credit_amount: plan.credit_amount,
            model_amount: plan.model_amount,
            credit_amount_plus: plan.credit_amount_plus,
            model_amount_plus: plan.model_amount_plus,
            currency: Currency::default(),
            price: plan.price_cents as f64 / 100.0,
            features: feature,
            cta: plan.cta,
            is_popular: plan.is_popular,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PricingViewList(Vec<PricingView>);
impl From<PlanModelList> for PricingViewList {
    fn from(mut list: PlanModelList) -> PricingViewList {
        list.0.sort_by_key(|p| p.id);
        Self(list.0.into_iter().map(PricingView::from).collect())
    }
}
impl From<PlanDomainList> for PricingViewList {
    fn from(mut list: PlanDomainList) -> Self {
        list.0.sort_by_key(|p| p.id);
        Self(list.0.into_iter().map(PricingView::from).collect())
    }
}

impl Default for PricingViewList {
    fn default() -> Self {
        Self(vec![])
    }
}
impl PricingView {

}
