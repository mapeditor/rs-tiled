use crate::{
    LayerTile, LayerTileData, MapTilesetGid, Result,
    util::{get_attrs, map_wrapper},
};

use super::util::parse_data_line;

/// The raw data of a [`FiniteTileLayer`]. Does not include a reference to its parent [`Map`](crate::Map).
#[derive(PartialEq, Clone, Default)]
pub struct FiniteTileLayerData {
    width: u32,
    height: u32,
    /// The tiles are arranged in rows.
    tiles: Vec<Option<LayerTileData>>,
}

impl std::fmt::Debug for FiniteTileLayerData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FiniteTileLayerData")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish()
    }
}

impl FiniteTileLayerData {
    /// Get the tile layer's width in tiles.
    #[inline]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Get the tile layer's height in tiles.
    #[inline]
    pub fn height(&self) -> u32 {
        self.height
    }

    pub(crate) fn new<R: std::io::BufRead>(
        elem: crate::util::XmlElement<'_, R>,
        width: u32,
        height: u32,
        tilesets: &[MapTilesetGid],
    ) -> Result<Self> {
        let (e, c) = get_attrs!(
            for v in (elem.attrs) {
                Some("encoding") => encoding = v.to_string(),
                Some("compression") => compression = v.to_string(),
            }
            (encoding, compression)
        );

        let tiles = parse_data_line(e, c, elem, tilesets)?;

        Ok(Self {
            width,
            height,
            tiles,
        })
    }

    /// Obtains the tile data present at the position given.
    ///
    /// If the position given is invalid or the position is empty, this function will return [`None`].
    ///
    /// This is enough for the tile ID, tileset index, or flip flags. The data does not
    /// carry the parent map. To resolve the reference to the tileset or tile definition,
    /// start with [`FiniteTileLayer::get_tile`].
    #[inline]
    pub fn get_tile_data(&self, x: i32, y: i32) -> Option<&LayerTileData> {
        if x < self.width as i32 && y < self.height as i32 && x >= 0 && y >= 0 {
            self.tiles[x as usize + y as usize * self.width as usize].as_ref()
        } else {
            None
        }
    }
}

map_wrapper!(
    #[doc = "A [`TileLayer`](super::TileLayer) with a defined bound (width and height)."]
    FiniteTileLayer => FiniteTileLayerData
);

impl<'map> FiniteTileLayer<'map> {
    /// Returns a map-backed view of the tile placed at the given position.
    ///
    /// Returns [`None`] for an empty cell or a position outside the layer.
    /// The [`LayerTile`] borrows the same [`LayerTileData`] returned by
    /// [`FiniteTileLayerData::get_tile_data`], along with the parent map. It dereferences
    /// to the data, so you can still read the tile ID and flip flags directly.
    ///
    /// A placed tile can exist even if its tileset lacks that tile definition.
    /// [`LayerTile::get_tile`] follows the reference and returns a separate [`crate::Tile`]
    /// only if the definition exists.
    ///
    /// # Example
    ///
    /// ```
    /// # use std::io::{self, Cursor};
    /// # use std::path::Path;
    /// # use tiled::{Loader, TileLayer};
    /// # let tmx = br#"<map version="1.10" orientation="orthogonal" width="3" height="1" tilewidth="16" tileheight="16">
    /// # <tileset firstgid="1" name="Signs" tilewidth="16" tileheight="16" tilecount="1" columns="0">
    /// #   <tile id="0"><image source="sign.png" width="16" height="16"/></tile>
    /// # </tileset>
    /// # <layer name="Foreground" width="3" height="1"><data encoding="csv">2147483649,0,2</data></layer>
    /// # </map>"#;
    /// # let mut loader = Loader::with_reader(|_: &Path| Ok::<_, io::Error>(Cursor::new(tmx)));
    /// # let map = loader.load_tmx_map("signs.tmx").unwrap();
    /// # let Some(TileLayer::Finite(layer)) =
    /// #     map.layers().next().and_then(|layer| layer.as_tile_layer())
    /// # else {
    /// #     panic!("expected a finite tile layer");
    /// # };
    /// // Use data alone to inspect or copy the placement record.
    /// let data = layer.get_tile_data(0, 0).unwrap();
    /// assert!(data.flip_h);
    /// let placement = *data;
    ///
    /// // Use the wrapper when you need to resolve references through the map.
    /// let placed = layer.get_tile(0, 0).unwrap();
    /// assert_eq!(*placed, placement);
    /// assert_eq!(placed.get_tileset().name, "Signs");
    /// let definition = placed.get_tile().unwrap();
    /// // Tile dereferences to TileData, so its fields are directly accessible.
    /// assert!(definition.image.is_some());
    ///
    /// // An empty cell and a missing definition are different cases.
    /// assert!(layer.get_tile(1, 0).is_none());
    /// assert!(layer.get_tile(2, 0).unwrap().get_tile().is_none());
    /// # assert!(layer.get_tile(-1, 0).is_none());
    /// ```
    #[inline]
    pub fn get_tile(&self, x: i32, y: i32) -> Option<LayerTile<'map>> {
        self.data
            .get_tile_data(x, y)
            .map(|data| LayerTile::new(self.map(), data))
    }
}
