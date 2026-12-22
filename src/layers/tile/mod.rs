#[cfg(feature = "xml")]
use std::collections::HashMap;

use crate::{Gid, Map, MapTilesetGid, RenderOrder, Tile, TileId, Tileset, util::map_wrapper};
#[cfg(feature = "xml")]
use crate::{
    Properties, Result,
    parse::xml::util::{XmlElement, get_attrs, parse_tag},
    parse_properties,
};

mod finite;
mod infinite;
#[cfg(any(feature = "xml", feature = "json"))]
mod util;
#[cfg(feature = "json")]
pub(crate) use util::decode_text;

pub use finite::*;
pub use infinite::*;

/// Identifies a tile placement and stores its flip and rotation flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerTileData {
    /// The index of the tileset this tile's in, relative to the tile's map. Guaranteed to be a
    /// valid index of the map tileset container, but **isn't guaranteed to actually contain
    /// this tile**.
    tileset_index: usize,
    /// The local ID of the tile in the tileset it's in.
    id: TileId,
    /// Whether this tile is flipped on its Y axis (horizontally).
    pub flip_h: bool,
    /// Whether this tile is flipped on its X axis (vertically).
    pub flip_v: bool,
    /// A diagonal flip, or a 60-degree clockwise rotation on hexagonal maps.
    pub flip_d: bool,
    /// A 120-degree clockwise rotation on hexagonal maps. Ignore this flag on other maps.
    pub rotate_hex_120: bool,
}

impl LayerTileData {
    /// Get the layer tile's tileset index. Guaranteed to be a
    /// valid index of the map tileset container, but **isn't guaranteed to actually contain
    /// this tile**.
    ///
    /// Use [`LayerTile::get_tile`] if you want to obtain the [`Tile`] that this layer tile is
    /// referencing.
    #[inline]
    pub fn tileset_index(&self) -> usize {
        self.tileset_index
    }

    /// Get the layer tile's local id within its parent tileset.
    #[inline]
    pub fn id(&self) -> TileId {
        self.id
    }

    /// Creates a new [`LayerTileData`] from a [`Gid`] and its placement flags.
    pub(crate) fn from_bits(bits: u32, tilesets: &[MapTilesetGid]) -> Option<Self> {
        let (gid, flags) = Gid::decode(bits);

        if gid == Gid::EMPTY {
            None
        } else {
            let (tileset_index, tileset) = crate::util::get_tileset_for_gid(tilesets, gid)?;
            let id = gid.0 - tileset.first_gid.0;

            Some(Self {
                tileset_index,
                id,
                flip_h: flags.flip_h,
                flip_v: flags.flip_v,
                flip_d: flags.flip_d,
                rotate_hex_120: flags.rotate_hex_120,
            })
        }
    }
}

/// The raw data of a [`TileLayer`]. Does not include a reference to its parent [`Map`](crate::Map).
///
/// The reason this data is not public is because with the current interface there is no way to
/// dereference [`TileLayer`] into this structure, and even if we could, it wouldn't make much
/// sense, since we can already deref from the finite/infinite tile layers themselves.
#[derive(Debug, PartialEq, Clone)]
pub(crate) enum TileLayerData {
    Finite(FiniteTileLayerData),
    Infinite(InfiniteTileLayerData),
}

#[cfg(feature = "xml")]
impl TileLayerData {
    pub(crate) fn new<R: std::io::BufRead>(
        elem: XmlElement<'_, R>,
        infinite: bool,
        tilesets: &[MapTilesetGid],
    ) -> Result<(Self, Properties)> {
        let (width, height) = get_attrs!(
            for v in (elem.attrs) {
                "width" => width ?= v.parse::<u32>(),
                "height" => height ?= v.parse::<u32>(),
            }
            (width, height)
        );
        let mut result = Self::Finite(Default::default());
        let mut properties = HashMap::new();
        parse_tag!(elem, {
            "data" => |elem| {
                if infinite {
                    result = Self::Infinite(InfiniteTileLayerData::new(elem, tilesets)?);
                } else {
                    result = Self::Finite(FiniteTileLayerData::new(elem, width, height, tilesets)?);
                }
                Ok(())
            },
            "properties" => |elem| {
                properties = parse_properties(elem)?;
                Ok(())
            },
        });

        Ok((result, properties))
    }
}

map_wrapper!(
    #[doc = "An instance of a [`Tile`] present in a [`TileLayer`]."]
    LayerTile => LayerTileData
);

impl<'map> LayerTile<'map> {
    /// Get a reference to the layer tile's referenced tile, if it exists.
    #[inline]
    pub fn get_tile(&self) -> Option<Tile<'map>> {
        self.get_tileset().get_tile(self.data.id)
    }
    /// Get a reference to the layer tile's referenced tileset.
    #[inline]
    pub fn get_tileset(&self) -> &'map Tileset {
        // SAFETY: `tileset_index` is guaranteed to be valid
        &self.map.tilesets()[self.data.tileset_index]
    }
}

/// An inclusive rectangle in absolute tile coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileBounds {
    /// Smallest X and Y coordinates.
    pub min: (i32, i32),
    /// Largest X and Y coordinates, included in the bounds.
    pub max: (i32, i32),
}

impl TileBounds {
    /// Creates bounds from inclusive lower and upper corners.
    ///
    /// If either minimum exceeds its maximum, the bounds are empty.
    pub const fn new(min: (i32, i32), max: (i32, i32)) -> Self {
        Self { min, max }
    }

    /// Returns whether either axis is empty.
    pub const fn is_empty(self) -> bool {
        self.min.0 > self.max.0 || self.min.1 > self.max.1
    }
}

// Select the storage layout once per row in next() and once per scan in fold().
enum LayerRows<F, I> {
    Finite(F),
    Infinite(I),
}

impl<F: Iterator, I: Iterator<Item = F::Item>> Iterator for LayerRows<F, I> {
    type Item = F::Item;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Finite(iter) => iter.next(),
            Self::Infinite(iter) => iter.next(),
        }
    }

    #[inline]
    fn fold<B, G: FnMut(B, Self::Item) -> B>(self, init: B, f: G) -> B {
        match self {
            Self::Finite(iter) => iter.fold(init, f),
            Self::Infinite(iter) => iter.fold(init, f),
        }
    }
}

// Leftmost x, y and a contiguous slice in increasing x order.
type RowSegment<'a> = (i32, i32, &'a [Option<LayerTileData>]);

#[inline]
fn occupied_tiles<'map>(
    map: &'map Map,
    rows: impl Iterator<Item = RowSegment<'map>> + 'map,
) -> impl Iterator<Item = ((i32, i32), LayerTile<'map>)> + 'map {
    rows.flat_map(move |(x, y, row)| {
        row.iter().enumerate().filter_map(move |(i, cell)| {
            let tile = LayerTile::new(map, cell.as_ref()?);
            Some(((x + i as i32, y), tile))
        })
    })
}

fn scan_axis<I: DoubleEndedIterator>(
    mut values: I,
    decreasing: bool,
) -> impl Iterator<Item = I::Item> {
    std::iter::from_fn(move || {
        if decreasing {
            values.next_back()
        } else {
            values.next()
        }
    })
}

/// A map layer containing tiles in some way. May be finite or infinite.
#[derive(Debug)]
pub enum TileLayer<'map> {
    /// An finite tile layer; Also see [`FiniteTileLayer`].
    Finite(FiniteTileLayer<'map>),
    /// An infinite tile layer; Also see [`InfiniteTileLayer`].
    Infinite(InfiniteTileLayer<'map>),
}

impl<'map> TileLayer<'map> {
    pub(crate) fn new(map: &'map Map, data: &'map TileLayerData) -> Self {
        match data {
            TileLayerData::Finite(data) => Self::Finite(FiniteTileLayer::new(map, data)),
            TileLayerData::Infinite(data) => Self::Infinite(InfiniteTileLayer::new(map, data)),
        }
    }

    /// Obtains the tile present at the position given.
    ///
    /// If the position given is invalid or the position is empty, this function will return [`None`].
    #[inline]
    pub fn get_tile(&self, x: i32, y: i32) -> Option<LayerTile<'map>> {
        match self {
            TileLayer::Finite(finite) => finite.get_tile(x, y),
            TileLayer::Infinite(infinite) => infinite.get_tile(x, y),
        }
    }

    /// Iterates over the occupied cells in either kind of tile layer.
    ///
    /// Coordinates are absolute tile positions. The iterator does not allocate
    /// or guarantee a rendering order. Use [`Self::tiles_in`] for ordered queries.
    #[inline]
    pub fn tiles(&self) -> impl Iterator<Item = ((i32, i32), LayerTile<'map>)> + 'map + use<'map> {
        let (map, rows) = match self {
            Self::Finite(layer) => (layer.map, LayerRows::Finite(layer.rows())),
            Self::Infinite(layer) => (layer.map, LayerRows::Infinite(layer.rows())),
        };
        occupied_tiles(map, rows)
    }

    /// Iterates over occupied cells inside inclusive bounds in the requested row order.
    ///
    /// Finishes each row before advancing to the next, including across internal
    /// chunk boundaries. Finite layers clip to their dimensions; infinite layers
    /// look up only chunk segments intersecting the query and skip missing chunks.
    /// Work still grows with the queried area, so prefer a tight viewport on a
    /// sparse map. Coordinates are absolute tile positions. The iterator does not allocate.
    ///
    /// For orthogonal maps, pass [`Map::render_order`]. For other orientations the
    /// order still applies to the tile grid; it is not a projected rendering order.
    /// In particular, this does not traverse isometric diagonals.
    pub fn tiles_in(
        &self,
        bounds: TileBounds,
        order: RenderOrder,
    ) -> impl Iterator<Item = ((i32, i32), LayerTile<'map>)> + 'map + use<'map> {
        let left = matches!(order, RenderOrder::LeftDown | RenderOrder::LeftUp);
        let up = matches!(order, RenderOrder::RightUp | RenderOrder::LeftUp);
        // Dispatch once per row segment so both layer types share the inner loop.
        let (map, segments) = match self {
            Self::Finite(layer) => (layer.map, LayerRows::Finite(layer.row_segments(bounds, up))),
            Self::Infinite(layer) => (
                layer.map,
                LayerRows::Infinite(layer.row_segments(bounds, left, up)),
            ),
        };
        segments.flat_map(move |(x, y, row)| {
            scan_axis(row.iter().enumerate(), left).filter_map(move |(i, cell)| {
                let tile = LayerTile::new(map, cell.as_ref()?);
                Some(((x + i as i32, y), tile))
            })
        })
    }

    /// The width of this layer, if finite, or `None` if infinite.
    ///
    /// ## Example
    /// ```
    /// use tiled::LayerType;
    /// use tiled::Loader;
    ///
    /// # #[cfg(not(feature = "xml"))] fn main() {}
    /// # #[cfg(feature = "xml")]
    /// # fn main() {
    /// # let map = Loader::new()
    /// #     .load_tmx_map("assets/tiled_base64_zlib.tmx")
    /// #     .unwrap();
    /// # let layer = match map.get_layer(0).unwrap().layer_type() {
    /// #     LayerType::Tiles(layer) => layer,
    /// #     _ => panic!("Layer #0 is not a tile layer"),
    /// # };
    /// #
    /// let width = match layer {
    ///     tiled::TileLayer::Finite(finite) => Some(finite.width()),
    ///     _ => None,
    /// };
    ///
    /// // These are both equal, and they achieve the same thing; However, matching on the layer
    /// // type is significantly more verbose. If you already know the layer type, then it is
    /// // slightly faster to use its respective width method.
    /// assert_eq!(width, layer.width());
    /// # }
    /// ```
    pub fn width(&self) -> Option<u32> {
        match self {
            TileLayer::Finite(finite) => Some(finite.width()),
            TileLayer::Infinite(_infinite) => None,
        }
    }

    /// The height of this layer, if finite, or `None` if infinite.
    ///
    /// ## Example
    /// ```
    /// use tiled::LayerType;
    /// use tiled::Loader;
    ///
    /// # #[cfg(not(feature = "xml"))] fn main() {}
    /// # #[cfg(feature = "xml")]
    /// # fn main() {
    /// # let map = Loader::new()
    /// #     .load_tmx_map("assets/tiled_base64_zlib.tmx")
    /// #     .unwrap();
    /// # let layer = match map.get_layer(0).unwrap().layer_type() {
    /// #     LayerType::Tiles(layer) => layer,
    /// #     _ => panic!("Layer #0 is not a tile layer"),
    /// # };
    /// #
    /// let height = match layer {
    ///     tiled::TileLayer::Finite(finite) => Some(finite.height()),
    ///     _ => None,
    /// };
    ///
    /// // These are both equal, and they achieve the same thing; However, matching on the layer
    /// // type is significantly more verbose. If you already know the layer type, then it is
    /// // slightly faster to use its respective height method.
    /// assert_eq!(height, layer.height());
    /// # }
    /// ```
    pub fn height(&self) -> Option<u32> {
        match self {
            TileLayer::Finite(finite) => Some(finite.height()),
            TileLayer::Infinite(_infinite) => None,
        }
    }
}
