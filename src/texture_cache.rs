//! Reuse uploaded source textures on warm Recents/Library opens. Identity comes
//! from the loader's version-checked immutable pixels, never just a filename.
use eframe::egui::{self, ColorImage, TextureHandle};
use std::{
    collections::VecDeque,
    sync::{Arc, Weak},
};
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_FILES: usize = 3;
#[derive(Default)]
pub struct SourceTextures {
    entries: VecDeque<(Weak<ColorImage>, TextureHandle)>,
    bytes: usize,
}
impl SourceTextures {
    pub fn get(&mut self, ctx: &egui::Context, image: Arc<ColorImage>) -> TextureHandle {
        // The loader owns the decoded pixels. Once it evicts them there can
        // be no more warm hits, so drop the upload at the next lookup too.
        self.entries.retain(|(pixels, texture)| {
            if pixels.strong_count() == 0 {
                self.bytes -= texture.byte_size();
                return false;
            }
            true
        });
        let key = Arc::downgrade(&image);
        if let Some(index) = self
            .entries
            .iter()
            .position(|(pixels, _)| Weak::ptr_eq(pixels, &key))
        {
            let entry = self.entries.remove(index).unwrap();
            let texture = entry.1.clone();
            self.entries.push_back(entry);
            return texture;
        }
        let bytes = image.pixels.len() * 4;
        let texture = ctx.load_texture("opened source", image, egui::TextureOptions::LINEAR);
        if bytes <= MAX_BYTES {
            while self.entries.len() >= MAX_FILES || self.bytes + bytes > MAX_BYTES {
                let Some((_, evicted)) = self.entries.pop_front() else {
                    break;
                };
                self.bytes -= evicted.byte_size();
            }
            self.bytes += bytes;
            self.entries.push_back((key, texture.clone()));
        }
        texture
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn pixels() -> Arc<ColorImage> {
        Arc::new(ColorImage::new([16, 16], vec![egui::Color32::WHITE; 256]))
    }
    #[test]
    fn warm_open_reuses_gpu_upload_but_replaced_pixels_do_not() {
        let ctx = egui::Context::default();
        let mut cache = SourceTextures::default();
        let image = pixels();
        let first = cache.get(&ctx, image.clone());
        assert_eq!(first.id(), cache.get(&ctx, image).id());
        assert_ne!(first.id(), cache.get(&ctx, pixels()).id());
    }
    #[test]
    fn uploaded_pixels_are_released_when_the_loader_evicts_them() {
        let ctx = egui::Context::default();
        let mut cache = SourceTextures::default();
        let image = pixels();
        let weak = Arc::downgrade(&image);
        let first = cache.get(&ctx, image);
        // Complete the frame so the renderer no longer holds the pending upload.
        drop(ctx.run(Default::default(), |_| {}));
        assert!(weak.upgrade().is_none());
        let second = cache.get(&ctx, pixels());
        assert_ne!(first.id(), second.id());
        assert_eq!(cache.entries.len(), 1);
        assert_eq!(cache.bytes, second.byte_size());
        // An editor holding the previous texture can still use it.
        assert_eq!(first.size(), [16, 16]);
    }
    #[test]
    fn least_recent_uploads_are_bounded_and_hidden_window_releases_cache() {
        let ctx = egui::Context::default();
        let mut cache = SourceTextures::default();
        let first = pixels();
        let first_id = cache.get(&ctx, first.clone()).id();
        let _ = cache.get(&ctx, first.clone());
        drop(first);
        for _ in 0..MAX_FILES {
            let _ = cache.get(&ctx, pixels());
        }
        assert!(
            cache
                .entries
                .iter()
                .all(|(_, texture)| texture.id() != first_id)
        );
        assert_eq!(cache.entries.len(), MAX_FILES);
        assert_eq!(cache.bytes, MAX_FILES * 16 * 16 * 4);
        cache.clear();
        assert_eq!(cache.bytes, 0);
        assert!(cache.entries.is_empty());
    }
}
