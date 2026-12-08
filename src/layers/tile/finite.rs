use crate::{LayerTile, LayerTileData, util::map_wrapper};
#[cfg(feature = "xml")]
use crate::{
    MapTilesetGid, Result,
    parse::xml::util::{XmlElement, get_attrs},
};

#[cfg(feature = "xml")]
use super::util::parse_data_line;

/// The raw data of a [`FiniteTileLayer`]. Does not include a reference to its parent [`Map`](crate::Map).
#[derive(PartialEq, Clone, Default)]
pub struct FiniteTileLayerData {
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// The tiles are arranged in rows.
    pub(crate) tiles: Vec<Option<LayerTileData>>,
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

    #[cfg(feature = "xml")]
    pub(crate) fn new<R: std::io::BufRead>(
        elem: XmlElement<'_, R>,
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

    /// Returns the cell's placement data, or [`None`] for an empty or out-of-bounds cell.
    ///
    /// Use [`FiniteTileLayer::get_tile`] to look up the tileset or tile definition.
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
    /// Iterates over occupied cells as ((x, y), tile), in row-major order.
    ///
    /// Coordinates are tile positions, not pixels. This is storage order,
    /// not necessarily the map's render order. The scan visits each stored
    /// cell once, including empty cells, without allocating.
    #[inline]
    pub fn tiles(&self) -> impl Iterator<Item = ((i32, i32), LayerTile<'map>)> + 'map + use<'map> {
        super::occupied_tiles(self.map, self.rows())
    }

    #[inline]
    pub(super) fn rows(&self) -> impl Iterator<Item = super::RowSegment<'map>> + 'map + use<'map> {
        let width = i32::try_from(self.data.width).unwrap_or(0) as usize;
        let height = if width == 0 {
            0
        } else {
            i32::try_from(self.data.height).unwrap_or(0) as usize
        };
        self.data
            .tiles
            .chunks(width.max(1))
            .take(height)
            .enumerate()
            .map(|(y, row)| (0, y as i32, row))
    }

    pub(super) fn row_segments(
        &self,
        bounds: super::TileBounds,
        up: bool,
    ) -> impl Iterator<Item = super::RowSegment<'map>> + 'map + use<'map> {
        let width = i32::try_from(self.width()).unwrap_or(0);
        let height = i32::try_from(self.height()).unwrap_or(0);
        let first = bounds.min.0.max(0);
        let last = bounds.max.0.min(width - 1);
        let min_y = bounds.min.1.max(0);
        let max_y = bounds.max.1.min(height - 1);
        let rows = self
            .data
            .tiles
            .chunks(width.max(1) as usize)
            .enumerate()
            .take(if first <= last {
                (max_y + 1).max(0) as usize
            } else {
                0
            })
            .skip(min_y as usize);
        super::scan_axis(rows, up).filter_map(move |(y, row)| {
            let end = ((last + 1) as usize).min(row.len());
            Some((first, y as i32, row.get(first as usize..end)?))
        })
    }

    /// Returns the placed tile with its map context, or [`None`] for an empty or out-of-bounds cell.
    /// If the tileset lacks the tile definition, [`LayerTile::get_tile`] returns [`None`].
    ///
    /// ```
    /// # #[cfg(feature = "xml")] {
    /// # let map = tiled::Loader::new().load_tmx_map("assets/tiled_flipped.tmx").unwrap();
    /// # let tiled::TileLayer::Finite(layer) = map.get_layer(0).unwrap().as_tile_layer().unwrap() else { unreachable!() };
    /// let placed = layer.get_tile(0, 0).unwrap();
    /// assert_eq!((placed.id(), placed.flip_h), (2, true));
    /// assert_eq!(placed.get_tileset().name, "tilesheet");
    /// # }
    /// ```
    #[inline]
    pub fn get_tile(&self, x: i32, y: i32) -> Option<LayerTile<'map>> {
        self.data
            .get_tile_data(x, y)
            .map(|data| LayerTile::new(self.map(), data))
    }
}
