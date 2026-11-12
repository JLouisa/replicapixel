import { MetaProvider, Title } from "@solidjs/meta";
import { Navigate, Route, Router } from "@solidjs/router";
import { lazy, Suspense } from "solid-js";
import { getConfig, getFeatures, getImages, getOrders, getPacks, getSession, getTrainingModels, getVideos } from "~/lib/api/queries";
import { detectLanguage, I18nProvider } from "~/lib/i18n";
import { studio } from "~/lib/links";
import { Toaster } from "~/lib/toast";
import StudioLayout from "~/pages/StudioLayout";
import "./app.css";

const Models = lazy(() => import("~/pages/Models"));
const CreateModel = lazy(() => import("~/pages/CreateModel"));
const Photo = lazy(() => import("~/pages/Photo"));
const FavoriteAlbum = lazy(() => import("~/pages/FavoriteAlbum"));
const DeletedAlbum = lazy(() => import("~/pages/DeletedAlbum"));
const Video = lazy(() => import("~/pages/Video"));
const Packs = lazy(() => import("~/pages/Packs"));
const Features = lazy(() => import("~/pages/Features"));
const Billing = lazy(() => import("~/pages/Billing"));
const Settings = lazy(() => import("~/pages/Settings"));
const NotFound = lazy(() => import("~/pages/NotFound"));

// `preload` starts the page's queries on link hover and in parallel with the
// lazy page chunk, like the htmx `preload="mouseover"` the sidebar used.
const preload = (...loaders: (() => unknown)[]) => () => loaders.forEach((load) => void load());

/** Same URLs as the Tera dashboard (controllers/dashboard.rs). */
export default function App() {
  return (
    <Router
      root={(props) => (
        <MetaProvider>
          <Title>ReplicaPixel</Title>
          <I18nProvider lang={detectLanguage()}>
            <Suspense>{props.children}</Suspense>
          </I18nProvider>
          <Toaster />
        </MetaProvider>
      )}
    >
      <Route path="/" component={() => <Navigate href={studio.photo} />} />
      <Route path="/studio" component={StudioLayout} preload={preload(getSession, getConfig)}>
        <Route path="/" component={() => <Navigate href={studio.photo} />} />
        <Route path="/models" component={Models} preload={preload(getTrainingModels)} />
        <Route path="/models/create" component={CreateModel} preload={preload(getConfig)} />
        <Route path="/photo" component={Photo} preload={preload(() => getImages("all"), getTrainingModels)} />
        <Route path="/album/favorite" component={FavoriteAlbum} preload={preload(() => getImages("favorite"))} />
        <Route path="/album/deleted" component={DeletedAlbum} preload={preload(() => getImages("deleted"))} />
        <Route path="/video" component={Video} preload={preload(getVideos)} />
        <Route path="/packs" component={Packs} preload={preload(getPacks, getTrainingModels)} />
        <Route path="/features" component={Features} preload={preload(getFeatures)} />
        <Route path="/billing" component={Billing} preload={preload(getOrders)} />
        <Route path="/settings" component={Settings} />
      </Route>
      <Route path="*404" component={NotFound} />
    </Router>
  );
}
