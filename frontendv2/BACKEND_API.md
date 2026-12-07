# Backend API used by frontendv2

The studio talks to the Rust backend through the JSON API in
`src/controllers/api_v2.rs`, plus a few older endpoints that already returned
JSON or nothing. The HTML endpoints the Tera dashboard uses are unchanged, so
the old dashboard keeps working as a fallback.

All endpoints authenticate with the JWT `auth` cookie (same origin) and return
**401** when it is missing, invalid, or belongs to a deleted account. The app
then redirects to `/login`. Errors are Loco JSON `{ error, description }`.

## `/api/v2` (src/controllers/api_v2.rs)

| Method & path | Body / query | Returns |
| --- | --- | --- |
| `GET /session` | | `{ user: UserView, credits: UserCreditsView, settings: UserSettingsView }` |
| `GET /config` | | `{ website_name, image_sizes, quality_models, video_seconds, video_cost, create_model, policy: { privacy, terms, model_consent } }` |
| `GET /models` | | `TrainingModelView[]` (all of the user's models) |
| `GET /models/{id}` | | `TrainingModelView` |
| `GET /models/status` | `?ids=1,2` | `TrainingModelView[]` (one poll for all cards) |
| `GET /images` | `?album=all\|favorite\|deleted&after={pid}` | `{ items: ImageView[], next_cursor }` |
| `GET /images/{pid}` | | `ImageView` |
| `GET /images/status` | `?pids=a,b` | `ImageView[]` |
| `POST /images/generate` | `ImageGenRequestParams` (1–20 images) | `{ items: ImageView[], credits }` |
| `PATCH /images/{pid}/favorite` | | `{ is_favorite }` |
| `GET /videos` | `?after={pid}` | `{ items: VideoView[], next_cursor }`, all statuses |
| `GET /videos/{pid}` | | `VideoView` |
| `GET /videos/status` | `?pids=a,b` | `VideoView[]` |
| `POST /videos/generate` | `VideoGenRequestParams` | `{ items: [VideoView], credits }` |
| `GET /packs` | | `PackView[]` (request language) |
| `POST /packs/generate` | `{ pack_pid, model_pid?, image_size }` | `{ items: ImageView[], credits }` |
| `GET /features` | | `FeatureView[]` (top 10, with `is_voted`) |
| `POST /features` | `{ title, description }` (≤30 / ≤140 chars) | `FeatureView`; the author is the session user |
| `PATCH /features/{id}/vote` | | `FeatureView` (toggled) |
| `GET /orders` | | `TransactionView[]` |
| `POST /auth/password-change` | `{ current_password, password, confirm_password }` | `204`, or `400` with a message |
| `DELETE /account` | `{ email }` (must match) | `204` + clears the auth cookie |

Lists use a stable cursor: newest first by `id`; `next_cursor` is the pid to
pass as `after`, or `null` on the last page. Status lists accept at most 100
ids.

### Account deletion (`DELETE /account`)

Implemented in `src/domain/domain_services/account_deletion.rs`:

- **Deleted:** images, videos and training models (rows and S3 objects), feature
  votes (vote counts are decremented), notifications, OAuth sessions, settings,
  credits.
- **Kept:** payment transactions (accounting records) and feature requests the
  user wrote. Both now point to an anonymized user row.
- **User row:** new `pid` (all existing JWTs stop working), placeholder email and
  name, a password value that can never verify, tokens and Stripe customer id
  cleared.
- **Not covered:** the customer object in Stripe and LoRA weights stored by
  fal.ai. Remove those in the respective dashboards if required.

## Older endpoints still used

| Call | Endpoint |
| --- | --- |
| Delete / restore image | `DELETE /api/images/{pid}`, `DELETE /api/images/restore/{pid}` |
| Download link | `GET /api/images/download/{pid}` |
| Delete video | `DELETE /api/videos/delete/{pid}` |
| Email / marketing / theme preference | `PATCH /settings/{email,marketing,dark-mode}/{value}`. It stores the opposite of the value sent, so the app sends `!desired` |
| Language | `POST /api/auth/language` |
| Stripe receipt | `GET /payment/order/receipt/{order_pid}` |
| New replica | `POST /api/models/upload`, browser `PUT` to S3, `PATCH /api/models/upload/completed/{pid}` |
| Logout | `GET /api/auth/logout` (returns 200 + `HX-Redirect`, so the app calls it, then navigates to `/login`) |

## Other backend changes made with the v2 API

- **fal → S3 copy is server-side.** The image webhook queues `ImageCopyWorker`
  (`src/workers/image_copy.rs`), which downloads the fal.ai image, uploads it to
  S3 and marks it Completed. Before, this only happened if a browser had the
  album open. The old dashboard's in-browser upload still works; whichever
  finishes first wins.
- **Webhooks are idempotent.** fal.ai retries webhooks; a repeat for an image,
  video or training model that already reached a final state is ignored, so a
  failure is refunded once.
- **"OK" without an image** used to leave the image stuck in Processing. It is
  now marked Failed and refunded.
- **Unauthenticated routes removed:** `GET /api/images/` (every user's images)
  and the scaffolded `/api/models` CRUD (`GET/POST /`, `GET/PUT/PATCH/DELETE
  /{id}`). `GET /api/models/check/{id}/{status}` now requires login and
  ownership.
- **Injection fix in the Tera dashboard:** `video_status/completed.html` and
  `pack_router.html` passed titles, prompts and descriptions into inline
  `onclick` JavaScript (`user_prompt | safe`). They now go through escaped
  `data-*` attributes.
- **Feature validation messages** said "at least" where they meant "at most".
- **Windows build:** `TcpKeepalive::with_retries` (Unix-only) is gated, so the
  crate compiles on Windows. Linux builds are unchanged.

## Later backend changes

- **Webhooks are signature-verified.** `controllers/webhooks.rs` checks fal.ai's
  ED25519 signature against its JWKS (`settings.fal_ai.webhook_verify`:
  `enforce` by default, `log` to only log failures).
- **Stuck generations are settled by the server.** Every 5 minutes the server
  asks fal.ai about generations whose webhook never came and finishes them, or
  refunds them once they fail or take too long; copies to S3 that failed are
  retried. The app picks this up through its status polling.
- **Language cookie.** `POST /api/auth/language` set the `lang` cookie to the
  previously saved language for logged-in users, so the app (which reads its
  language from that cookie) only switched on a second try. It now sets the
  chosen one.
- **Login lands in the studio with a page load.** A successful login answers
  `HX-Redirect: /studio/models`, and `/login` redirects a logged-in user to
  `/studio/photo`. Both rendered Tera dashboard HTML before, which bypassed
  this app.
