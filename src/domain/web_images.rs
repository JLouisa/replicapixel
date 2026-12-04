//! Website images: the homepage pictures, the gallery and the pack showcase
//! images. Pictures that users generate are not website images; they stay in S3.
//!
//! Website images are stored by key: the path in the `replicapixel-web` bucket,
//! which is also the path under `assets/static/images/web` in this repo, for
//! example `packs/cosplay/a97bb59a-be4f-4b3f-92b5-e8c25a03e361.webp`. The
//! database and the code keep only keys. [`web_image_url`] turns a key into a
//! URL when a page is rendered (the `web_image` filter in templates), so cached
//! data never holds the URL of a source that has gone away.
//!
//! [`spawn_source_checks`] picks the source at startup and every 12 hours:
//! CloudFront if it serves a test image, otherwise S3 directly, otherwise the
//! copy in this repo, which the app serves itself. The repo copy is also the
//! backup in the browser: `assets/static/js/image-fallback.js` swaps any
//! CloudFront or S3 image that fails to load for it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Once;
use std::time::Duration;

const CLOUDFRONT_HOST: &str = "d2npyy9ae7osp9.cloudfront.net";
/// The CloudFront distribution in front of the `replicapixel-web` bucket.
pub const CLOUDFRONT_URL: &str = "https://d2npyy9ae7osp9.cloudfront.net";
/// The `replicapixel-web` bucket itself (public read).
pub const S3_URL: &str = "https://replicapixel-web.s3.eu-central-1.amazonaws.com";
/// Where the app serves `assets/static/images/web`: the static middleware
/// serves `assets/static` at `/static`.
pub const LOCAL_URL: &str = "/static/images/web";

/// Image requested to test a source. It must exist in the bucket and in the repo.
const TEST_IMAGE_KEY: &str = "others/logo.svg";
const CHECK_EVERY: Duration = Duration::from_secs(12 * 60 * 60);
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum WebImageSource {
    /// The copy in this repo, served by the app.
    Local = 0,
    S3 = 1,
    CloudFront = 2,
}

static SOURCE: AtomicU8 = AtomicU8::new(WebImageSource::Local as u8);

impl WebImageSource {
    /// The source picked by the last check: `Local` until the first check finishes.
    pub fn current() -> Self {
        match SOURCE.load(Ordering::Relaxed) {
            2 => Self::CloudFront,
            1 => Self::S3,
            _ => Self::Local,
        }
    }

    fn make_current(self) {
        SOURCE.store(self as u8, Ordering::Relaxed);
    }

    pub fn base_url(self) -> &'static str {
        match self {
            Self::CloudFront => CLOUDFRONT_URL,
            Self::S3 => S3_URL,
            Self::Local => LOCAL_URL,
        }
    }
}

/// URL of a website image from the current source.
///
/// Takes a key. Data saved before keys were used also works: a full CloudFront
/// or S3 URL of the bucket, or a `/static/images/web/...` path, is reduced to
/// its key first. Anything else, such as another site's URL, comes back as is.
pub fn web_image_url(key_or_url: &str) -> String {
    url_from(WebImageSource::current(), key_or_url)
}

/// URL of a website image in the repo copy, whatever the current source.
pub fn local_web_image_url(key: &str) -> String {
    url_from(WebImageSource::Local, key)
}

fn url_from(source: WebImageSource, key_or_url: &str) -> String {
    match web_image_key(key_or_url) {
        Some(key) => format!("{}/{}", source.base_url(), encode_key(&key)),
        None => key_or_url.to_string(),
    }
}

/// The key that `value` refers to: `value` itself when it is a key, or the
/// path of a CloudFront, S3 or `/static/images/web` URL of a website image.
/// `None` for anything else.
pub fn web_image_key(value: &str) -> Option<String> {
    let value = value.trim();
    let path = if let Some(path) = value
        .strip_prefix(LOCAL_URL)
        .and_then(|rest| rest.strip_prefix('/'))
    {
        path.to_string()
    } else if let Some(rest) = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
    {
        let (host, path) = rest.split_once('/')?;
        let is_bucket = host == CLOUDFRONT_HOST
            || (host.starts_with("replicapixel-web.s3") && host.ends_with(".amazonaws.com"));
        if !is_bucket {
            return None;
        }
        // S3 reads "+" in a URL path as a space: "packs/sexy+halloween/" is
        // the folder "sexy halloween".
        path.replace('+', " ")
    } else if value.is_empty() || value.starts_with('/') || value.contains(':') {
        return None;
    } else {
        return Some(value.to_string());
    };
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let key = urlencoding::decode(path).ok()?.into_owned();
    (!key.is_empty()).then_some(key)
}

/// Percent-encodes each segment of a key, so names with spaces work in URLs.
fn encode_key(key: &str) -> String {
    key.split('/')
        .map(|segment| urlencoding::encode(segment).into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Asks CloudFront, then S3, for the test image and returns the first that
/// serves it, or `Local` when neither does.
pub async fn check_sources(client: &reqwest::Client) -> WebImageSource {
    first_available(
        client,
        &[
            (WebImageSource::CloudFront, CLOUDFRONT_URL),
            (WebImageSource::S3, S3_URL),
        ],
    )
    .await
}

async fn first_available(
    client: &reqwest::Client,
    candidates: &[(WebImageSource, &str)],
) -> WebImageSource {
    for &(source, base_url) in candidates {
        let url = format!("{base_url}/{}", encode_key(TEST_IMAGE_KEY));
        match client.head(&url).send().await {
            Ok(response) if response.status().is_success() => return source,
            Ok(response) => {
                tracing::warn!(?source, status = %response.status(), "website images: source unavailable");
            }
            Err(err) => tracing::warn!(?source, error = %err, "website images: source unreachable"),
        }
    }
    WebImageSource::Local
}

/// Starts the source check in the background: now, then every 12 hours.
/// Calling it again does nothing.
pub fn spawn_source_checks() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        tokio::spawn(async {
            let client = match reqwest::Client::builder().timeout(CHECK_TIMEOUT).build() {
                Ok(client) => client,
                Err(err) => {
                    tracing::error!(error = %err, "website images: no HTTP client, serving the repo copy");
                    return;
                }
            };
            loop {
                let source = check_sources(&client).await;
                source.make_current();
                tracing::info!(?source, base_url = source.base_url(), "website images source");
                tokio::time::sleep(CHECK_EVERY).await;
            }
        });
    });
}

/// Tera filter `web_image`: `{{ pack.main_image | web_image }}`. Takes a key
/// (see [`web_image_url`]) or a list of keys; other values pass through.
pub fn web_image_filter(
    value: &tera::Value,
    _args: &HashMap<String, tera::Value>,
) -> tera::Result<tera::Value> {
    use tera::Value;
    let resolve = |item: &Value| match item {
        Value::String(key) => Value::String(web_image_url(key)),
        other => other.clone(),
    };
    Ok(match value {
        Value::Array(items) => Value::Array(items.iter().map(resolve).collect()),
        other => resolve(other),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use WebImageSource::{CloudFront, Local, S3};

    #[test]
    fn keys_pass_through_and_old_urls_are_reduced_to_keys() {
        let key = |value: &str| web_image_key(value);
        assert_eq!(
            key("gallery/nature2.webp").as_deref(),
            Some("gallery/nature2.webp")
        );
        assert_eq!(
            key("packs/sexy halloween/a.webp").as_deref(),
            Some("packs/sexy halloween/a.webp")
        );
        assert_eq!(
            key("https://d2npyy9ae7osp9.cloudfront.net/packs/sexy+halloween/a.webp").as_deref(),
            Some("packs/sexy halloween/a.webp")
        );
        assert_eq!(
            key("https://replicapixel-web.s3.eu-central-1.amazonaws.com/others/dalle.webp?x=1")
                .as_deref(),
            Some("others/dalle.webp")
        );
        assert_eq!(
            key("/static/images/web/packs/gourmet%20chef/b.webp").as_deref(),
            Some("packs/gourmet chef/b.webp")
        );
        for other in [
            "",
            "https://picsum.photos/id/31/400/500",
            "https://other-bucket.s3.eu-central-1.amazonaws.com/packs/a.webp",
            "/static/css/output.css",
            "data:image/png;base64,AAAA",
        ] {
            assert_eq!(key(other), None, "{other}");
        }
    }

    #[test]
    fn urls_use_the_source_and_encode_spaces() {
        let key = "packs/sexy halloween/a.webp";
        assert_eq!(
            url_from(CloudFront, key),
            "https://d2npyy9ae7osp9.cloudfront.net/packs/sexy%20halloween/a.webp"
        );
        assert_eq!(
            url_from(S3, key),
            "https://replicapixel-web.s3.eu-central-1.amazonaws.com/packs/sexy%20halloween/a.webp"
        );
        assert_eq!(
            url_from(Local, key),
            "/static/images/web/packs/sexy%20halloween/a.webp"
        );
        assert_eq!(
            url_from(
                Local,
                "https://d2npyy9ae7osp9.cloudfront.net/gallery/machina1.webp"
            ),
            "/static/images/web/gallery/machina1.webp"
        );
        assert_eq!(
            url_from(S3, "https://picsum.photos/id/1"),
            "https://picsum.photos/id/1"
        );
    }

    #[test]
    fn filter_resolves_strings_and_lists() {
        let args = HashMap::new();
        let resolved = web_image_filter(&tera::Value::from("gallery/a.webp"), &args).unwrap();
        assert!(resolved.as_str().unwrap().ends_with("/gallery/a.webp"));
        let list = tera::Value::from(vec!["gallery/a.webp", "gallery/b c.webp"]);
        let resolved = web_image_filter(&list, &args).unwrap();
        assert!(resolved[1]
            .as_str()
            .unwrap()
            .ends_with("/gallery/b%20c.webp"));
        assert_eq!(
            web_image_filter(&tera::Value::Null, &args).unwrap(),
            tera::Value::Null
        );
    }

    #[tokio::test]
    async fn picks_the_first_source_that_serves_the_test_image() {
        let app = axum::Router::new().route(
            &format!("/up/{TEST_IMAGE_KEY}"),
            axum::routing::get(|| async { "ok" }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let (up, down) = (format!("{server}/up"), format!("{server}/down"));
        let first = |cloudfront: &str, s3: &str| {
            let candidates = [(CloudFront, cloudfront.to_string()), (S3, s3.to_string())];
            let client = client.clone();
            async move {
                let candidates: Vec<_> = candidates.iter().map(|(s, u)| (*s, u.as_str())).collect();
                first_available(&client, &candidates).await
            }
        };
        assert_eq!(first(&up, &up).await, CloudFront);
        assert_eq!(first(&down, &up).await, S3);
        assert_eq!(first(&down, &down).await, Local);
    }
}
