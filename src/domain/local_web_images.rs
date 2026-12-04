//! The repo copy of the website images in `assets/static/images/web`: the
//! `gallery/`, `others/` and `packs/<pack>/` folders, laid out like the
//! `replicapixel-web` bucket (see `crate::domain::web_images`).
//!
//! This module lists that copy for when the database cannot be read: there
//! are no pack images to build the homepage gallery from, so it is built from
//! the files here instead.

use rand::seq::{IndexedRandom, SliceRandom};
use rand::Rng;
use std::path::Path;

/// Folder holding the repo copy, relative to the working directory, like the
/// static middleware's `assets/static`.
pub const LOCAL_WEB_IMAGES_DIR: &str = "assets/static/images/web";

const IMAGE_EXTENSIONS: [&str; 6] = ["webp", "jpg", "jpeg", "png", "avif", "gif"];

/// Keys of the images in the repo copy, grouped like the bucket.
#[derive(Debug, Default)]
pub struct LocalWebImages {
    /// One list per `packs/<pack>/` folder that holds images.
    packs: Vec<Vec<String>>,
    /// The `gallery/` images.
    gallery: Vec<String>,
}

impl LocalWebImages {
    /// Lists the local copy. A missing or unreadable folder gives empty lists
    /// rather than an error: this runs when something else has already failed.
    pub async fn load() -> Self {
        Self::load_from(Path::new(LOCAL_WEB_IMAGES_DIR)).await
    }

    async fn load_from(dir: &Path) -> Self {
        let packs_dir = dir.join("packs");
        let mut packs = Vec::new();
        for pack in entry_names(&packs_dir, Entry::Folder).await {
            let images = image_keys(&packs_dir.join(&pack), &format!("packs/{pack}")).await;
            if !images.is_empty() {
                packs.push(images);
            }
        }
        let gallery = image_keys(&dir.join("gallery"), "gallery").await;
        Self { packs, gallery }
    }

    /// Images for the homepage gallery: one random image from each pack plus
    /// every `gallery/` image, in random order.
    pub fn pick_gallery_images<R: Rng + ?Sized>(&self, rng: &mut R) -> Vec<String> {
        let mut images: Vec<String> = self
            .packs
            .iter()
            .filter_map(|pack| pack.choose(rng).cloned())
            .chain(self.gallery.iter().cloned())
            .collect();
        images.shuffle(rng);
        images
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Entry {
    Folder,
    Image,
}

/// Keys of the image files directly in `dir`, whose key prefix is `prefix`.
async fn image_keys(dir: &Path, prefix: &str) -> Vec<String> {
    entry_names(dir, Entry::Image)
        .await
        .into_iter()
        .map(|file| format!("{prefix}/{file}"))
        .collect()
}

/// Sorted names of the folders or image files directly in `dir`. Hidden
/// entries and names that are not UTF-8 are skipped.
async fn entry_names(dir: &Path, kind: Entry) -> Vec<String> {
    let mut names = Vec::new();
    let Ok(mut entries) = tokio::fs::read_dir(dir).await else {
        return names;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let Ok(file_type) = entry.file_type().await else {
            continue;
        };
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let wanted = match kind {
            Entry::Folder => file_type.is_dir(),
            Entry::Image => file_type.is_file() && is_image(&name),
        };
        if wanted && !name.starts_with('.') {
            names.push(name);
        }
    }
    names.sort();
    names
}

fn is_image(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            IMAGE_EXTENSIONS
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A throwaway copy of the bucket layout under the system temp folder.
    fn fixture(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("replicapixel-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (path, file) in [
            ("packs/sexy halloween", "a.webp"),
            ("packs/sexy halloween", "b.WEBP"),
            ("packs/cosplay", "c.jpg"),
            ("packs/no-images", "notes.txt"),
            ("gallery", "angel.webp"),
            ("gallery", ".hidden.webp"),
            ("others", "studio.webp"),
        ] {
            fs::create_dir_all(dir.join(path)).unwrap();
            fs::write(dir.join(path).join(file), b"").unwrap();
        }
        dir
    }

    #[tokio::test]
    async fn lists_pack_and_gallery_images_as_keys() {
        let dir = fixture("list");
        let local = LocalWebImages::load_from(&dir).await;
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            local.packs,
            vec![
                vec!["packs/cosplay/c.jpg".to_string()],
                vec![
                    "packs/sexy halloween/a.webp".to_string(),
                    "packs/sexy halloween/b.WEBP".to_string(),
                ],
            ]
        );
        assert_eq!(local.gallery, vec!["gallery/angel.webp".to_string()]);
    }

    #[tokio::test]
    async fn missing_folder_gives_no_images() {
        let local = LocalWebImages::load_from(Path::new("does/not/exist")).await;
        assert!(local.packs.is_empty() && local.gallery.is_empty());
        assert!(local.pick_gallery_images(&mut rand::rng()).is_empty());
    }

    #[tokio::test]
    async fn picks_one_image_per_pack_plus_the_gallery() {
        let dir = fixture("pick");
        let local = LocalWebImages::load_from(&dir).await;
        fs::remove_dir_all(&dir).unwrap();

        let picked = local.pick_gallery_images(&mut rand::rng());
        assert_eq!(picked.len(), 3, "{picked:?}");
        assert_eq!(
            picked
                .iter()
                .filter(|key| key.starts_with("packs/sexy halloween/"))
                .count(),
            1
        );
        assert!(picked.contains(&"packs/cosplay/c.jpg".to_string()));
        assert!(picked.contains(&"gallery/angel.webp".to_string()));
    }
}
