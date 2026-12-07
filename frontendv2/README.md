# frontendv2: the ReplicaPixel studio in SolidJS

This is a port of `assets/views/dashboard` (Tera + htmx + Alpine) to a SolidJS
single-page app (Solid 1.9, @solidjs/router, Vite 8, Tailwind 4 + daisyUI 5).
It covers every `/studio/*` page. The home page, auth, payment and policy pages
stay on the Rust server.

## Run it

Requires Node `^20.19` or `>=22.12` (Vite 8).

```bash
cd frontendv2
npm install
npm run build             # static files in dist/, which the Rust server serves at /studio
npm run dev               # or: hot reload on http://localhost:3000/studio/photo
```

The Rust server serves `dist/` at `/studio`: `settings.dashboard.kind` (env
`DASHBOARD`) is `spa` in every config and when the setting is missing; `tera`
brings back the old dashboard. It does not start when `dist/` was not built.
Rebuild after changing the app; `npm run dev` is the faster loop.

The app uses the Rust JSON API in `src/controllers/api_v2.rs`, documented in
[BACKEND_API.md](BACKEND_API.md). With `VITE_USE_MOCKS=true` (in `.env`, see
`.env.example`) every API call is answered by in-browser data that mirrors the
Rust view models instead, so the UI runs without the backend; a prompt
containing "fail" simulates a refunded fal.ai failure. The flag is read at
build time: mock data is only bundled when it is on.

## How it fits with the Rust app

```
browser ──/studio/*──────────────▶ static SPA (dist/, index.html fallback)
        └─everything else─────────▶ Loco (/api, /settings, /payment, /static, home, login, …)
```

- **One origin.** Loco serves `dist/` at `/studio/` (`src/initializers/studio.rs`)
  and falls back to `index.html` for deep links like `/studio/album/deleted`;
  the Tera dashboard routes are then not mounted. Every other path is Loco as
  before, so the httpOnly JWT `auth` cookie is sent with every API call
  automatically. Logging in, and the home page's studio buttons, load `/studio`
  as a full page. In dev, the Vite proxy does the same: every path outside
  `/studio` goes to `BACKEND_URL`, so logging in, `/api` calls and links to `/`
  all work from `localhost:3000`.
- **API calls** live in `src/lib/api/api.ts`, built on `http.ts` (`fetch` with
  credentials). A 401 sends the browser to `/login`, as the Tera handlers did.
  Reads are cached and revalidated with the router's `query`/`createAsync`
  (`src/lib/api/queries.ts`).
- **A different origin** for the API (`VITE_API_URL`) works, but then Loco needs
  CORS with credentials and suitable cookie `SameSite` settings.
- **i18n** reads `assets/i18n/shared.ftl` and `<lang>/dashboard.ftl` (shared
  with the Tera pages), plus `<lang>/studio.ftl` (strings added for this app, in
  all five languages), through `@fluent/bundle`. The language comes from the
  `lang` cookie, then the browser's languages.
- **Static files** (fonts, favicon) are still served by Loco under `/static`.

## Template → Solid map

| Tera / JS | Solid |
| --- | --- |
| `dashboard_base*.html`, `#dashboard_content` swaps | `src/app.tsx` (route table) + `pages/StudioLayout.tsx` |
| `navbar/navbar.html`, `navbar_user_partial.html` | `components/layout/Navbar.tsx` |
| `dashboard_sidebar/dashboard_sidebar.html` | `components/layout/Sidebar.tsx` (`<A>` replaces `hx-get` / `hx-push-url`; route `preload` replaces `preload="mouseover"`) |
| `partials/parts/navbar_mobile/*`, `setupMobileMenu()` | `components/layout/MobileMenu.tsx` |
| `training_models/training_models_partial.html` | `pages/Models.tsx` |
| `training_models_loading_partial.html` (8s polling per card) | `components/models/TrainingModelCard.tsx` + one batched poll in `pages/Models.tsx` |
| `training_model_form.html`, `dropzone.html`, Alpine `createModelForm` | `pages/CreateModel.tsx`, `components/models/CreateModelForm.tsx`, `Dropzone.tsx` |
| `photo/photo_partial.html`, `photo_router.html` | `components/photo/AlbumPage.tsx` (`pages/Photo`, `FavoriteAlbum`, `DeletedAlbum`) |
| `photo/cards/*` (2s polling per tile, S3 copy script) | `components/photo/ImageTile.tsx`; polling batched in `lib/polling.ts`, S3 copy moved to the backend |
| `photo/image_card_dialog.html`, favorite/delete buttons | `components/photo/ImageDialog.tsx` |
| `photo/create_image_partial.html`, Alpine `imageGenForm` | `components/photo/CreateImageForm.tsx` |
| `video/*`, `videoDialog()`, Alpine `videoGenForm` | `pages/Video.tsx`, `components/video/*` |
| `packs/*`, `packDialog()` | `pages/Packs.tsx`, `components/packs/PackDialog.tsx` |
| `features/*` | `pages/Features.tsx` |
| `billing/billing_partial.html`, `fetchAndOpenReceipt()` | `pages/Billing.tsx` |
| `settings/*` | `pages/Settings.tsx` |
| `partials/svg/*.html` | `components/icons/svgs.ts` (markup copied unchanged) |
| Alpine `toast` store | `lib/toast.tsx` |
| htmx `intersect once` infinite scroll | `lib/paged.ts` + `components/common/LoadMore.tsx` |

Not ported: `account/` and `notification/` (static mock-ups with no route in
`controllers/dashboard.rs`) and `photo/old/image_partial.html` (dead code).

## Bugs in the Tera dashboard that the port fixes

- `photo_partial.html` / `video_partial.html`: the `{% if %}` around the
  generation form closed after the outer `</div>`, so with no credits the page
  lost its closing tags and title script.
- `pack_dialog.html`: the "Buy credits" branch emitted a `</form>` with no
  opening tag. The form showed only above 6 credits, then was hidden unless
  credits exceeded the pack price (off by one), which could leave an empty area.
  It now uses one rule (credits ≥ pack price, matching the backend), otherwise
  "Buy credits".
- The navbar user menu used `hidden xs:block`. `xs` is not a Tailwind breakpoint,
  so the logout dropdown never showed.
- `videoDialog()` / `packDialog()` took titles, prompts and descriptions as quoted
  strings inside inline `onclick` attributes, which broke on quotes (and
  `user_prompt | safe` was injected there). Data is now passed as props. The
  Tera templates were also fixed (see BACKEND_API.md).
- Toast colours stuck after a warning or error (`isError` / `isWarn` were never reset).
  `handleError()` showed errors as green success toasts.
- The video form set `isLoading` before validating and never reset it on an empty prompt.
- Dropzone: object URLs leaked on every render, and the video preview called an
  undefined `loadFile`.
- Duplicate element ids (`email_notifications_toggle` on three toggles,
  `#advanced-options` twice in the video form, two `user_credits` spans).
- Sidebar settings item used the "packs" tooltip key.
- Image download always asks `/api/images/download/{pid}`. `lib.js` special-cased
  one hard-coded dev bucket URL.

## Improvements on top of the port

- **One request per generation.** Images are requested in one call (the backend
  already queues one fal.ai job per image). The old 4-image batches with
  2-second sleeps left partial batches when the tab closed.
- **Batched status polling** (`lib/polling.ts`): one request per tick for all
  in-progress images (2s), videos (5s) and models (8s). The old dashboard polled
  once per item: 20 generating images meant 10 requests per second.
- **The fal.ai → S3 copy runs on the server** (`ImageCopyWorker`), so it no
  longer depends on the album being open.
- **Failed generations are visible.** Failed images show a "Generation failed,
  credit refunded" tile instead of vanishing, and the credit counter refreshes.
- **Out of credits:** the prompt bars stay visible but disabled, with a buy
  button. The image count is capped at the remaining credits.
- **One theme setting:** the navbar toggle and the Settings switch drive the same
  store (`lib/theme.ts`): applied instantly, stored per browser, saved to the
  account. A browser with no stored choice adopts the account setting.
- **Account deletion works** (anonymize + purge, see BACKEND_API.md) once the
  typed email matches.
- **Replica upload:** photos are downscaled to 2048px before zipping. Zip entries
  are numbered, so duplicate file names no longer overwrite each other. The
  upload shows progress.
- **Pagination** uses server cursors (`next_cursor`) instead of guessing from
  page sizes. Generated items are inserted at the top without reloading the list.
- **Logout** calls the API, then navigates. The endpoint answers 200 with an
  htmx header, so a plain link left a blank page.
- **Removed dead controls:** navbar search, the disabled video-length buttons,
  "Change photo", billing "Load more".
- **Translations:** every UI string goes through i18n (74 new keys in
  `studio.ftl`, translated into es/de/nl/it).

## Retiring the old dashboard

This app is the dashboard everywhere, production included: the Docker image
builds it (the `studio` stage) and ships `dist/` where
`settings.dashboard.spa_dir` expects it. The Tera dashboard is only a fallback
(`DASHBOARD=tera`). Once it is no longer needed:

1. Remove the `tera` option: `DashboardKind`, its branch in `App::routes` and
   `dashboard.kind` in the configs (`spa_dir` stays).
2. Remove the `/studio` routes and handlers in `src/controllers/dashboard.rs`
   and `src/views/dashboard.rs`, and `assets/views/dashboard/`.
3. Remove the htmx-only handlers and their Tera views/partials:
   `images::check_image`, `images::image_infinite_handler`,
   `images::img_s3_upload_completed`, `images::generate_image`,
   `images::favorite_toggle`, `video::generate`, `video::check_video_status`,
   `video::video_infinite_handler`, `training_models::check_model`,
   `packs::generate_packs_images`, `features::add`, `features::vote`,
   `auth::change_password`, and `home::render_dashboard_extend_partial` /
   `home::render_dashboard_extend_packs_partial` (no page links to them since
   the home and pack pages link to `/studio` directly).
4. In `frontend/`, drop the Alpine stores `imageGenForm`, `videoGenForm` and
   `createModelForm`, and the htmx helpers in `frontend/lib/api.ts`. In
   `assets/static/js/lib.js`, drop `uploadImageFromUrlToS3`,
   `downloadImageWithLink` (with its hard-coded bucket check),
   `fetchAndOpenReceipt`, `videoProcessing` and `updateVideoCard`.
5. Remove keys from `dashboard.ftl` only once no Tera page uses them.

## Windows note

If the terminal's working directory has a lowercase drive letter (`f:\dev`, as
in some VS Code terminals), Vite resolves modules as `F:\…` while config paths
start with `f:\…`, and imports from `assets/i18n` break in dev. `vite.config.ts`
normalises the drive letter of `root` and the aliases.
