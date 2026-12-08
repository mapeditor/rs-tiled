use std::sync::Arc;

use sfml::{
    SfBox,
    graphics::{FloatRect, Texture},
};
use tiled::Tileset;

/// A container for a tileset and the texture it references.
pub struct Tilesheet {
    texture: SfBox<Texture>,
    tileset: Arc<Tileset>,
}

impl Tilesheet {
    /// Create a tilesheet from a Tiled tileset, loading its texture along the way.
    pub fn from_tileset(tileset: Arc<Tileset>) -> Self {
        let tileset_image = tileset.image.as_ref().unwrap();

        let texture = {
            let texture_path = &tileset_image
                .source
                .to_str()
                .expect("obtaining valid UTF-8 path");
            Texture::from_file(texture_path).unwrap()
        };

        Tilesheet { texture, tileset }
    }

    pub fn texture(&self) -> &Texture {
        &self.texture
    }

    pub fn tile_rect(&self, id: u32) -> Option<FloatRect> {
        let (_, region) = self.tileset.tile_image_region(id)?;
        Some(FloatRect {
            left: region.x as f32,
            top: region.y as f32,
            width: region.width as f32,
            height: region.height as f32,
        })
    }
}
