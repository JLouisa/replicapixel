# users:

Loco Generated

# Training Models:

cargo loco generate scaffold training_models pid:uuid_col! users:references name:string! age:tiny_int! sex:string! ethnicity:string! type_model:string! eye_color:string! bald:bool! steps:int! create_mask:bool! is_style:bool! trigger_word:string! tensor_path:string thumbnail:string training_status:string! fal_output:json! output_images:json fal_ai_request_id:string s3_key:string! is_verified:bool! --api

# Images:

cargo loco generate scaffold images pid:uuid_col! users:references training_models:references user_prompt:string! sys_prompt:string! num_inference_steps:int! content_type:string! status:string! image_size:string! fal_ai_request_id:string width:int height:int image_url:string image_url_s3:string is_favorite:bool! deleted_at:tstz --api

<!-- ========================================== -->

# Packs:

cargo loco generate scaffold packs pid:uuid_col! name:string! description:string pack_prompts:string! credits:int! amount:int! image_url:string --api

# Subscriptions:

cargo loco generate scaffold subscriptions pid:uuid_col! users:references plan:string! payment_id:string order_id:string --api

# UserCredits:

cargo loco generate scaffold user_credits pid:uuid_col! users:references credit_amount:int! model_amount:int! --api

# Transactions:

cargo loco generate scaffold transactions pid:uuid_col! users:references credit_amount:int! model_amount:int! currency:string! payment_id:string order_id:string plan:string! status:string! --api

## Add more columns

cargo loco g migration AddSexToTrainings sex:string!
cargo loco g migration AddUserToTrainings users:references
cargo loco g migration RemoveZip_urlFromTrainings zip_url:string!
cargo loco g migration AddFavoriteAndDeletedToImages is_favorite:bool! is_deleted:bool!
cargo loco g migration AddModel_amountToUser_credits model_amount:int!
cargo loco g migration AddPack_idToImages packs:references

## Script:

cargo loco generate controller settings --htmx

You can apply it:

$ cargo loco db migrate

### Schema changes (SeaORM)

The schema is the SeaORM migrations in `migration/src`, one per table
(`m..._create_<table>`), written like any Loco migration (`table_auto_tz`,
`pk_auto`, foreign keys, indexes). The schema was managed with Prisma until
December 2026; the tables keep Prisma's names ("Users", "Images", ...) and
Postgres enum types (`migration/src/enums.rs`). Tables, indexes and enum types
are only created when missing, so a database Prisma built takes these
migrations without change. The server runs pending migrations at startup
(`auto_migrate`).

cargo loco g migration <Name> [columns]   # new migration in migration/src
cargo loco db migrate                     # apply pending migrations
cargo loco db entities                    # regenerate src/models/_entities from the database
cargo loco db seed                        # plans, packs and translations (src/fixtures/*.sql);
                                          # test users too, except in production

## Create Controller

cargo loco generate controller features --htmx

#

<html>
  #
  <body>
    # Dear {{name}}, # Welcome to Loco! You can now log in to your account. # Before you get
    started, please verify your account by clicking the link below: #
    <a href="{{domain}}/api/auth/verify/{{verifyToken}}"> # Verify Your Account # </a> #
    <p>Best regards,<br />The Loco Team</p>
    #
  </body>

</html>
  #

## Run Server with Worker for Mail

cargo loco start --server-and-worker
cargo loco watch --server-and-worker
bun run dev

// GooglePayload {
// aud: "xxxxxx.apps.googleusercontent.com",
// exp: 1231344342,
// iat: 1231432344,
// iss: "https://accounts.google.com",
// sub: "1253264256242341245445",
// at_hash: None,
// azp: Some(
// "xxxxxx.apps.googleusercontent.com",
// ),
// email: Some(
// "john.doe@gmail.com",
// ),
// email_verified: Some(
// true,
// ),
// family_name: Some(
// "Doe",
// ),
// given_name: Some(
// "John",
// ),
// hd: None,
// locale: None,
// name: Some(
// "John Doe",
// ),
// nonce: None,
// picture: Some(
// "https://lh3.googleusercontent.com/a/ACg8ocJVeIbSPhfNWcHzJkA3G_hTcgIBl3ohc4AuScNAHrmWnea7LQ=s96-c",
// ),
// nbf: Some(
// 12341235345,
// ),
// jti: Some(
// "fasdfasf098790sa7f9asfa09dsf",
// ),
// }

Generics and Traits:
| Name | Meaning / Convention |
| ------------- | --------------------------------------------------------------------------- |
| `T` | **Type** — most common generic placeholder |
| `U`, `V`, `W` | Additional generic types (e.g. for functions with more than one type) |
| `E` | **Error** — often used for error types |
| `R` | **Return** type or **Result** |
| `K`, `V` | **Key**, **Value** — used in key-value contexts (e.g., in maps) |
| `S` | **Source**, **String**, or **Self-like** types |
| `D` | **Deserializer** or **Data** |
| `F` | **Function** — usually a closure or function pointer |
| `I` | **Iterator** or **Input** |
| `B` | Often used for **buffer** or **body** (like in your case — valid and clear) |

pub fn new<K: Into<String>>(key: K) -> Self {
key.into()
}

# pg_dump -h 37.27.212.159 -p 5432 -U postgres -d pictora_dev > backup.sql

Stripe:
stripe login
stripe listen --forward-to localhost:5150/api/webhooks/stripe

Docker:
sudo docker build -t replicapixel:latest .
sudo docker images | grep replicapixel
sudo docker run --env-file .env -p 3000:3000 replicapixel:latest
