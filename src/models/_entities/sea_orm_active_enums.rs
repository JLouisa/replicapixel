use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use strum::{Display, EnumIter, EnumString};

#[derive(
    Debug,
    Clone,
    Copy,
    Display,
    PartialEq,
    Eq,
    EnumIter,
    DeriveActiveEnum,
    Serialize,
    Deserialize,
    PartialOrd,
    Ord,
)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "sex")]
#[derive(Default)]
pub enum Sex {
    #[sea_orm(string_value = "Male")]
    #[default]
    Male,
    #[sea_orm(string_value = "Female")]
    Female,
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    EnumIter,
    DeriveActiveEnum,
    EnumString,
    Display,
    Serialize,
    Deserialize,
    PartialOrd,
    Ord,
)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "plan_names")]
pub enum PlanNames {
    #[sea_orm(string_value = "Basic")]
    #[strum(to_string = "basic")]
    #[serde(rename = "basic")]
    Basic,
    #[sea_orm(string_value = "Premium")]
    #[strum(to_string = "premium")]
    #[serde(rename = "premium")]
    Premium,
    #[sea_orm(string_value = "Max")]
    #[strum(to_string = "max")]
    #[serde(rename = "max")]
    Max,
    #[sea_orm(string_value = "BasicPlus")]
    #[strum(to_string = "basicplus")]
    #[serde(rename = "basicplus")]
    BasicPlus,
    #[sea_orm(string_value = "PremiumPlus")]
    #[strum(to_string = "premiumplus")]
    #[serde(rename = "premiumplus")]
    PremiumPlus,
    #[sea_orm(string_value = "MaxPlus")]
    #[strum(to_string = "maxplus")]
    #[serde(rename = "maxplus")]
    MaxPlus,
}

#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize, Deserialize)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "plan_category")]
pub enum PlanCategory {
    #[sea_orm(string_value = "Main")]
    Main,
    #[sea_orm(string_value = "Sub")]
    Sub,
}

#[derive(
    Debug,
    Clone,
    Copy,
    Display,
    PartialEq,
    Eq,
    EnumIter,
    DeriveActiveEnum,
    Serialize,
    Deserialize,
    PartialOrd,
    Ord,
)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "status")]
#[derive(Default)]
pub enum Status {
    #[sea_orm(string_value = "Completed")]
    Completed,
    #[sea_orm(string_value = "Training")]
    Training,
    #[sea_orm(string_value = "Pending")]
    #[default]
    Pending,
    #[sea_orm(string_value = "Processing")]
    Processing,
    #[sea_orm(string_value = "Failed")]
    Failed,
    #[sea_orm(string_value = "Cancelled")]
    Cancelled,
}

#[derive(
    Serialize, Deserialize, Debug, Clone, Copy, EnumIter, Display, DeriveActiveEnum, PartialEq, Eq,
)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "image_format")]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum ImageFormat {
    #[sea_orm(string_value = "png")]
    #[strum(to_string = "png")]
    Png,
    #[sea_orm(string_value = "jpg")]
    #[strum(to_string = "jpg")]
    #[default]
    Jpeg,
    #[sea_orm(string_value = "zip")]
    #[strum(to_string = "zip")]
    Zip,
}

#[derive(
    Clone,
    Copy,
    Debug,
    Serialize,
    Deserialize,
    EnumIter,
    Display,
    EnumString,
    DeriveActiveEnum,
    PartialEq,
    Eq,
)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "language")]
#[derive(Default)]
pub enum Language {
    #[sea_orm(string_value = "English")]
    #[strum(to_string = "en-US")]
    #[serde(rename = "en-US")]
    #[default]
    English,
    #[sea_orm(string_value = "Spanish")]
    #[strum(to_string = "es-ES")]
    #[serde(rename = "es-ES")]
    Spanish,
    #[sea_orm(string_value = "German")]
    #[strum(to_string = "de-DE")]
    #[serde(rename = "de-DE")]
    German,
    #[sea_orm(string_value = "Italian")]
    #[strum(to_string = "it-IT")]
    #[serde(rename = "it-IT")]
    Italian,
    #[sea_orm(string_value = "Dutch")]
    #[strum(to_string = "nl-NL")]
    #[serde(rename = "nl-NL")]
    Dutch,
}

#[derive(
    Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize, Deserialize, PartialOrd, Ord,
)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "notification")]
pub enum Notification {
    #[sea_orm(string_value = "Message")]
    Message,
    #[sea_orm(string_value = "System_update")]
    SystemUpdate,
    #[sea_orm(string_value = "Promotion")]
    Promotion,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, EnumIter, Serialize, Deserialize, Display, DeriveActiveEnum,
)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "eye_color")]
#[derive(Default)]
pub enum EyeColor {
    #[sea_orm(string_value = "Brown")]
    #[default]
    Brown,
    #[sea_orm(string_value = "Blue")]
    Blue,
    #[sea_orm(string_value = "Green")]
    Green,
    #[sea_orm(string_value = "Grey")]
    Grey,
    #[sea_orm(string_value = "Hazel")]
    Hazel,
    #[sea_orm(string_value = "Red")]
    Red,
}

#[derive(
    Clone,
    Copy,
    Debug,
    Serialize,
    Deserialize,
    EnumIter,
    Display,
    DeriveActiveEnum,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "ethnicity")]
#[derive(Default)]
pub enum Ethnicity {
    #[sea_orm(string_value = "White")]
    #[default]
    White,
    #[sea_orm(string_value = "Black")]
    Black,
    #[sea_orm(string_value = "Pacific")]
    Pacific,
    #[sea_orm(string_value = "Hispanic")]
    Hispanic,
    #[sea_orm(string_value = "Asian")]
    Asian,
    #[sea_orm(string_value = "SouthEastAsian")]
    #[serde(rename = "South East Asian")]
    #[strum(to_string = "South East Asian")]
    SouthEastAsian,
    #[sea_orm(string_value = "SouthAsian")]
    #[serde(rename = "South Asian")]
    #[strum(to_string = "South Asian")]
    SouthAsian,
    #[sea_orm(string_value = "MiddleEastern")]
    #[serde(rename = "Middle Eastern")]
    #[strum(to_string = "Middle Eastern")]
    MiddleEastern,
}

#[derive(
    Clone,
    Copy,
    Debug,
    Serialize,
    Deserialize,
    EnumIter,
    Display,
    DeriveActiveEnum,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "emotion")]
pub enum Emotion {
    #[sea_orm(string_value = "Neutral")]
    Neutral,
    #[sea_orm(string_value = "Anger")]
    Anger,
    #[sea_orm(string_value = "Disgust")]
    Disgust,
    #[sea_orm(string_value = "Fear")]
    Fear,
    #[sea_orm(string_value = "Happy")]
    Happy,
    #[sea_orm(string_value = "Sad")]
    Sad,
    #[sea_orm(string_value = "Surprise")]
    Surprise,
}

#[derive(
    Clone, Copy, Debug, Serialize, Deserialize, EnumIter, Display, DeriveActiveEnum, PartialEq, Eq,
)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "based_on")]
#[derive(Default)]
pub enum BasedOn {
    #[sea_orm(string_value = "RealPerson")]
    #[serde(rename = "Based on a real person")]
    #[strum(to_string = "Based on a real person")]
    #[default]
    RealPerson,
    #[sea_orm(string_value = "CreateInfluencerAI")]
    #[serde(rename = "Create a new AI influencer")]
    #[strum(to_string = "Create a new AI influencer")]
    CreateInfluencerAI,
}

#[derive(
    Clone,
    Copy,
    Debug,
    Serialize,
    Deserialize,
    EnumString,
    EnumIter,
    PartialEq,
    Eq,
    Display,
    DeriveActiveEnum,
)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "image_size")]
#[derive(Default)]
pub enum ImageSize {
    #[strum(to_string = "512x512 (Square)")]
    #[sea_orm(string_value = "Square")]
    #[serde(rename = "square")]
    #[default]
    Square,
    #[strum(to_string = "1024x1024 (Square HD)")]
    #[sea_orm(string_value = "SquareHD")]
    #[serde(rename = "square_hd")]
    SquareHD,
    #[strum(to_string = "768x1024 (Portrait 4:3)")]
    #[sea_orm(string_value = "Portrait43")]
    #[serde(rename = "portrait_4_3")]
    Portrait43,
    #[strum(to_string = "576x1024 (Portrait 16:9)")]
    #[sea_orm(string_value = "Portrait169")]
    #[serde(rename = "portrait_16_9")]
    Portrait169,
    #[strum(to_string = "1024x768 (Landscape 4:3)")]
    #[sea_orm(string_value = "Landscape43")]
    #[serde(rename = "landscape_4_3")]
    Landscape43,
    #[strum(to_string = "1024x576 (Landscape 16:9)")]
    #[sea_orm(string_value = "Landscape169")]
    #[serde(rename = "landscape_16_9")]
    Landscape169,
}

#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize, Deserialize)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "theme_preference")]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum ThemePreference {
    #[sea_orm(string_value = "Light")]
    #[strum(to_string = "light")]
    Light,
    #[sea_orm(string_value = "Dark")]
    #[strum(to_string = "dark")]
    #[default]
    Dark,
    #[sea_orm(string_value = "System")]
    #[strum(to_string = "system")]
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize, Deserialize)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "feature_status")]
pub enum FeatureStatus {
    #[sea_orm(string_value = "Suggested")]
    Suggested,
    #[sea_orm(string_value = "Planned")]
    Planned,
    #[sea_orm(string_value = "In_progress")]
    InProgress,
    #[sea_orm(string_value = "Completed")]
    Completed,
    #[sea_orm(string_value = "Rejected")]
    Rejected,
}

#[derive(Serialize, Debug, Clone, EnumString)]
pub enum CheckOutStatus {
    Succeeded,
    Cancelled,
    Processing,
}

#[derive(
    Debug, Clone, PartialEq, Eq, Display, Serialize, Deserialize, PartialOrd, Ord, Default,
)]
pub enum Currency {
    #[strum(to_string = "$")]
    #[serde(rename = "$")]
    #[default]
    USA,
    #[strum(to_string = "€")]
    #[serde(rename = "€")]
    EUR,
    #[strum(to_string = "£")]
    #[serde(rename = "£")]
    GBP,
}

#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize, Deserialize)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "account")]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum Account {
    #[sea_orm(string_value = "Website")]
    #[strum(to_string = "website")]
    #[default]
    Website,
    #[sea_orm(string_value = "Google")]
    #[strum(to_string = "google")]
    Google,
    #[sea_orm(string_value = "Github")]
    #[strum(to_string = "github")]
    Github,
}

#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize, Deserialize)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "role")]
#[derive(Default)]
pub enum Role {
    #[sea_orm(string_value = "Admin")]
    Admin,
    #[sea_orm(string_value = "User")]
    #[default]
    User,
}

#[derive(Debug, Clone, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize, Deserialize)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "aspect_ratio")]
pub enum AspectRatio {
    #[sea_orm(string_value = "Widescreen")]
    #[strum(to_string = "16:9 (widescreen)")]
    #[serde(rename = "widescreen")]
    Widescreen,
    #[sea_orm(string_value = "Portrait")]
    #[strum(to_string = "9:16 (portrait)")]
    #[serde(rename = "portrait")]
    Portrait,
    #[sea_orm(string_value = "Square")]
    #[strum(to_string = "1:1 (Square)")]
    #[serde(rename = "square")]
    Square,
}
impl AspectRatio {
    pub fn to_fal_api(&self) -> String {
        match self {
            AspectRatio::Widescreen => "16:9".to_string(),
            AspectRatio::Portrait => "9:16".to_string(),
            AspectRatio::Square => "1:1".to_string(),
        }
    }
}
