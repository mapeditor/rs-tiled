//! Structures related to Tiled maps.

use std::{
    collections::HashMap,
    fmt,
    path::{Path, PathBuf},
    str::FromStr,
    sync::Arc,
};

use crate::{
    EmbeddedParseResultType, Layer, ResourceCache, ResourceReader,
    error::Result,
    layers::{LayerData, LayerTag},
    properties::{Color, Properties, parse_properties},
    tile::TileId,
    tileset::Tileset,
    util::{get_attrs, parse_tag},
};

pub(crate) struct MapTilesetGid {
    pub first_gid: Gid,
    pub tileset: Arc<Tileset>,
}

/// All Tiled map files will be parsed into this. Holds all the layers and tilesets.
#[derive(PartialEq, Clone)]
pub struct Map {
    pub(crate) version: String,
    /// The path first used in a [`ResourceReader`] to load this map.
    pub source: PathBuf,
    /// The way tiles are laid out in the map.
    pub orientation: Orientation,
    /// The order in which the tiles of tile layers are rendered (only relevant for orthogonal
    /// maps).
    pub render_order: RenderOrder,
    /// Width of the map, in tiles.
    ///
    /// ## Note
    /// There is no guarantee that this value will be the same as the width from its tile layers.
    pub width: u32,
    /// Height of the map, in tiles.
    ///
    /// ## Note
    /// There is no guarantee that this value will be the same as the height from its tile layers.
    pub height: u32,
    /// Tile width, in pixels.
    ///
    /// ## Note
    /// This value along with [`Self::tile_height`] determine the general size of the map, and
    /// individual tiles may have different sizes. As such, there is no guarantee that this value
    /// will be the same as the one from the tilesets the map is using.
    pub tile_width: u32,
    /// Tile height, in pixels.
    ///
    /// ## Note
    /// This value along with [`Self::tile_width`] determine the general size of the map, and
    /// individual tiles may have different sizes. As such, there is no guarantee that this value
    /// will be the same as the one from the tilesets the map is using.
    pub tile_height: u32,
    /// The horizontal skew of the tile grid in pixels (used by oblique maps).
    ///
    /// Each row of tiles is shifted horizontally by this amount relative to the row above it,
    /// resulting in a horizontal shear factor of `skew_x / tile_height`.
    pub skew_x: i32,
    /// The vertical skew of the tile grid in pixels (used by oblique maps).
    ///
    /// Each column of tiles is shifted vertically by this amount relative to the column to its
    /// left, resulting in a vertical shear factor of `skew_y / tile_width`.
    pub skew_y: i32,
    /// The X coordinate of the parallax origin in pixels, relative to which all layers are
    /// scrolled by their parallax factor.
    pub parallax_origin_x: f32,
    /// The Y coordinate of the parallax origin in pixels, relative to which all layers are
    /// scrolled by their parallax factor.
    pub parallax_origin_y: f32,
    /// The length of the side of a hexagonal tile in pixels (used by tile layers on hexagonal maps).
    pub hex_side_length: Option<i32>,
    /// The stagger axis of Hexagonal/Staggered map.
    pub stagger_axis: StaggerAxis,
    /// The stagger index of Hexagonal/Staggered map.
    pub stagger_index: StaggerIndex,
    /// The tilesets present on this map.
    pub(crate) tilesets: Vec<Arc<Tileset>>,
    // Kept in the same order as tilesets by both map readers.
    pub(crate) tileset_first_gids: Vec<Gid>,
    /// The layers present in this map.
    pub(crate) layers: Vec<LayerData>,
    /// The custom properties of this map.
    pub properties: Properties,
    /// The background color of this map, if any.
    pub background_color: Option<Color>,
    pub(crate) infinite: bool,
    /// The type of the map, which is arbitrary and set by the user.
    pub user_type: String,
}

impl fmt::Debug for Map {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Map")
            .field("version", &self.version)
            .field("orientation", &self.orientation)
            .field("render_order", &self.render_order)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("tile_width", &self.tile_width)
            .field("tile_height", &self.tile_height)
            .field("skew_x", &self.skew_x)
            .field("skew_y", &self.skew_y)
            .field("parallax_origin_x", &self.parallax_origin_x)
            .field("parallax_origin_y", &self.parallax_origin_y)
            .field("hex_side_length", &self.hex_side_length)
            .field("stagger_axis", &self.stagger_axis)
            .field("stagger_index", &self.stagger_index)
            .field("tilesets", &format!("{} tilesets", self.tilesets.len()))
            .field("layers", &format!("{} layers", self.layers.len()))
            .field("properties", &self.properties)
            .field("background_color", &self.background_color)
            .field("infinite", &self.infinite)
            .field("user_type", &self.user_type)
            .finish()
    }
}

impl Map {
    /// The TMX format version this map was saved to. Equivalent to the map file's `version`
    /// attribute.
    pub fn version(&self) -> &str {
        self.version.as_ref()
    }

    /// Whether this map is infinite. An infinite map has no fixed size and can grow in all
    /// directions. Its layer data is stored in chunks. This value determines whether the map's
    /// tile layers are [`FiniteTileLayer`](crate::FiniteTileLayer)s or [`crate::InfiniteTileLayer`](crate::InfiniteTileLayer)s.
    pub fn infinite(&self) -> bool {
        self.infinite
    }
}

impl Map {
    /// Get a reference to the map's tilesets.
    #[inline]
    pub fn tilesets(&self) -> &[Arc<Tileset>] {
        self.tilesets.as_ref()
    }

    /// Returns a map-local global tile ID (GID) without placement flags.
    ///
    /// The tileset index is the index in [the map's tilesets](Self::tilesets),
    /// and the tile ID is local to that tileset. This constant-time lookup
    /// does not check whether the tileset defines that local ID. The result
    /// must be nonzero, fit in the lower 28 bits, and be below the next
    /// tileset's first GID if there is one. An invalid index or result
    /// returns `None`. A tile in a different map may have a different GID.
    #[inline]
    pub fn tile_gid(&self, tileset_index: usize, id: TileId) -> Option<u32> {
        let first_gid = self.tileset_first_gids.get(tileset_index)?.0;
        let gid = first_gid.checked_add(id)?;
        if gid == Gid::EMPTY.0
            || gid > Gid::ID_MASK
            || self
                .tileset_first_gids
                .get(tileset_index + 1)
                .is_some_and(|next| gid >= next.0)
        {
            return None;
        }
        Some(gid)
    }

    /// Get an iterator over top-level layers in the map in ascending order of their layer index.
    ///
    /// Note: "top-level" means that if a map has layers of `LayerDataType::Group` type, you
    /// need to recursively enumerate those group layers.
    ///
    /// ## Example
    /// ```
    /// # use tiled::Loader;
    /// #
    /// # fn main() {
    /// # struct Renderer;
    /// # impl Renderer {
    /// #     fn render(&self, _: tiled::TileLayer) {}
    /// # }
    /// # let my_renderer = Renderer;
    /// # let map = Loader::new()
    /// #     .load_tmx_map("assets/tiled_group_layers.tmx")
    /// #     .unwrap();
    /// #
    /// let tile_layers = map.layers().filter_map(|layer| match layer.layer_type() {
    ///     tiled::LayerType::Tiles(layer) => Some(layer),
    ///     _ => None,
    /// });
    ///
    /// for layer in tile_layers {
    ///     my_renderer.render(layer);
    /// }
    /// # }
    /// ```
    #[inline]
    pub fn layers(&self) -> impl ExactSizeIterator<Item = Layer<'_>> {
        self.layers.iter().map(move |layer| Layer::new(self, layer))
    }

    /// Returns the top-level layer that has the specified index, if it exists.
    pub fn get_layer(&self, index: usize) -> Option<Layer<'_>> {
        self.layers.get(index).map(|data| Layer::new(self, data))
    }
}

impl Map {
    pub(crate) fn parse_xml<R: std::io::BufRead>(
        elem: crate::util::XmlElement<'_, R>,
        map_path: &Path,
        reader: &mut impl ResourceReader,
        cache: &mut impl ResourceCache,
    ) -> Result<Map> {
        let (
            (
                c,
                infinite,
                user_type,
                user_class,
                render_order,
                skew_x,
                skew_y,
                parallax_origin_x,
                parallax_origin_y,
                stagger_axis,
                stagger_index,
                hex_side_length,
            ),
            (v, o, w, h, tw, th),
        ) = get_attrs!(
            for v in (elem.attrs) {
                Some("backgroundcolor") => colour ?= v.parse(),
                Some("infinite") => infinite = v == "1",
                Some("type") => user_type ?= v.parse(),
                Some("class") => user_class ?= v.parse(),
                Some("renderorder") => render_order ?= v.parse::<RenderOrder>(),
                Some("skewx") => skew_x ?= v.parse::<i32>(),
                Some("skewy") => skew_y ?= v.parse::<i32>(),
                Some("parallaxoriginx") => parallax_origin_x ?= v.parse::<f32>(),
                Some("parallaxoriginy") => parallax_origin_y ?= v.parse::<f32>(),
                Some("staggeraxis") => stagger_axis ?= v.parse::<StaggerAxis>(),
                Some("staggerindex") => stagger_index ?= v.parse::<StaggerIndex>(),
                Some("hexsidelength") => hex_side_length ?= v.parse(),
                "version" => version = v.to_string(),
                "orientation" => orientation ?= v.parse::<Orientation>(),
                "width" => width ?= v.parse::<u32>(),
                "height" => height ?= v.parse::<u32>(),
                "tilewidth" => tile_width ?= v.parse::<u32>(),
                "tileheight" => tile_height ?= v.parse::<u32>(),
            }
            ((colour, infinite, user_type, user_class, render_order, skew_x, skew_y, parallax_origin_x, parallax_origin_y, stagger_axis, stagger_index, hex_side_length), (version, orientation, width, height, tile_width, tile_height))
        );

        let infinite = infinite.unwrap_or(false);
        let user_type = user_type.or(user_class).unwrap_or_default();
        let render_order = render_order.unwrap_or_default();
        let skew_x = skew_x.unwrap_or(0);
        let skew_y = skew_y.unwrap_or(0);
        let parallax_origin_x = parallax_origin_x.unwrap_or(0.0);
        let parallax_origin_y = parallax_origin_y.unwrap_or(0.0);
        let stagger_axis = stagger_axis.unwrap_or_default();
        let stagger_index = stagger_index.unwrap_or_default();

        // We can only parse sequentally, but tilesets are guaranteed to appear before layers.
        // So we can pass in tileset data to layer construction without worrying about unfinished
        // data usage.
        let mut layers = Vec::new();
        let mut properties = HashMap::new();
        let mut tilesets = Vec::new();

        parse_tag!(elem, {
            "tileset" => |elem| {
                let res = Tileset::parse_xml_in_map(elem, map_path, reader, cache)?;
                match res.result_type {
                    EmbeddedParseResultType::ExternalReference { tileset_path } => {
                        let tileset = crate::parse::external_tileset(&tileset_path, reader, cache)?;

                        tilesets.push(MapTilesetGid{first_gid: res.first_gid, tileset});
                    }
                    EmbeddedParseResultType::Embedded { tileset } => {
                        tilesets.push(MapTilesetGid{first_gid: res.first_gid, tileset: Arc::new(*tileset)});
                    },
                };
                Ok(())
            },
            "layer" => |elem| {
                layers.push(LayerData::new(
                    elem,
                    LayerTag::Tiles,
                    infinite,
                    map_path,
                    &tilesets,
                    None,
                    reader,
                    cache
                )?);
                Ok(())
            },
            "imagelayer" => |elem| {
                layers.push(LayerData::new(
                    elem,
                    LayerTag::Image,
                    infinite,
                    map_path,
                    &tilesets,
                    None,
                    reader,
                    cache
                )?);
                Ok(())
            },
            "objectgroup" => |elem| {
                layers.push(LayerData::new(
                    elem,
                    LayerTag::Objects,
                    infinite,
                    map_path,
                    &tilesets,
                    None,
                    reader,
                    cache
                )?);
                Ok(())
            },
            "group" => |elem| {
                layers.push(LayerData::new(
                    elem,
                    LayerTag::Group,
                    infinite,
                    map_path,
                    &tilesets,
                    None,
                    reader,
                    cache
                )?);
                Ok(())
            },
            "properties" => |elem| {
                properties = parse_properties(elem)?;
                Ok(())
            },
        });

        let (tilesets, tileset_first_gids) = tilesets
            .into_iter()
            .map(|ts| (ts.tileset, ts.first_gid))
            .unzip();

        Ok(Map {
            version: v,
            source: map_path.to_owned(),
            orientation: o,
            render_order,
            width: w,
            height: h,
            tile_width: tw,
            tile_height: th,
            skew_x,
            skew_y,
            parallax_origin_x,
            parallax_origin_y,
            hex_side_length,
            stagger_axis,
            stagger_index,
            tilesets,
            tileset_first_gids,
            layers,
            properties,
            background_color: c,
            infinite,
            user_type,
        })
    }
}

// Specifies whether the odd or even rows/columns are shifted half a tile
// right/down. Only applies to Staggered and Hexagonal map orientations.
#[derive(Debug, PartialEq, Eq, Copy, Clone, Default)]
#[allow(missing_docs)]
pub enum StaggerIndex {
    Even,
    #[default]
    Odd,
}

#[derive(Debug)]
/// An error arising from trying to parse an [`StaggerIndex`] that is not valid.
pub struct StaggerIndexError {
    /// The invalid string found.
    pub str_found: String,
}

impl std::fmt::Display for StaggerIndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_fmt(format_args!(
            "failed to parse stagger index, valid options are `even`, `odd` \
        but got `{}` instead",
            self.str_found
        ))
    }
}

impl FromStr for StaggerIndex {
    type Err = StaggerIndexError;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "even" => Ok(StaggerIndex::Even),
            "odd" => Ok(StaggerIndex::Odd),
            _ => Err(StaggerIndexError {
                str_found: s.to_owned(),
            }),
        }
    }
}

// Specifies which axis is staggered. Only applies to Staggered and Hexagonal
// map orientations.
#[derive(Debug, PartialEq, Eq, Copy, Clone, Default)]
#[allow(missing_docs)]
pub enum StaggerAxis {
    X,
    #[default]
    Y,
}

#[derive(Debug)]
/// An error arising from trying to parse an [`StaggerAxis`] that is not valid.
pub struct StaggerAxisError {
    /// The invalid string found.
    pub str_found: String,
}

impl std::fmt::Display for StaggerAxisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_fmt(format_args!(
            "failed to parse stagger axis, valid options are `x`, `y` \
        but got `{}` instead",
            self.str_found
        ))
    }
}

impl FromStr for StaggerAxis {
    type Err = StaggerAxisError;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "x" => Ok(StaggerAxis::X),
            "y" => Ok(StaggerAxis::Y),
            _ => Err(StaggerAxisError {
                str_found: s.to_owned(),
            }),
        }
    }
}

/// The order in which the tiles of tile layers are rendered. In all cases, the map is drawn
/// row-by-row. Only relevant for orthogonal maps.
#[derive(Debug, Default, PartialEq, Eq, Copy, Clone)]
#[allow(missing_docs)]
pub enum RenderOrder {
    #[default]
    RightDown,
    RightUp,
    LeftDown,
    LeftUp,
}

#[derive(Debug)]
/// An error arising from trying to parse a [`RenderOrder`] that is not valid.
pub struct RenderOrderParseError {
    /// The invalid string found.
    pub str_found: String,
}

impl std::fmt::Display for RenderOrderParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_fmt(format_args!(
            "failed to parse render order, valid options are `right-down`, `right-up`, \
        `left-down` and `left-up` but got `{}` instead",
            self.str_found
        ))
    }
}

impl FromStr for RenderOrder {
    type Err = RenderOrderParseError;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "right-down" => Ok(RenderOrder::RightDown),
            "right-up" => Ok(RenderOrder::RightUp),
            "left-down" => Ok(RenderOrder::LeftDown),
            "left-up" => Ok(RenderOrder::LeftUp),
            _ => Err(RenderOrderParseError {
                str_found: s.to_owned(),
            }),
        }
    }
}

impl fmt::Display for RenderOrder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenderOrder::RightDown => write!(f, "right-down"),
            RenderOrder::RightUp => write!(f, "right-up"),
            RenderOrder::LeftDown => write!(f, "left-down"),
            RenderOrder::LeftUp => write!(f, "left-up"),
        }
    }
}

/// Represents the way tiles are laid out in a map.
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
#[allow(missing_docs)]
pub enum Orientation {
    Orthogonal,
    Isometric,
    Staggered,
    Hexagonal,
    Oblique,
}

#[derive(Debug)]
/// An error arising from trying to parse an [`Orientation`] that is not valid.
pub struct OrientationParseError {
    /// The invalid string found.
    pub str_found: String,
}

impl std::fmt::Display for OrientationParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_fmt(format_args!("failed to parse orientation, valid options are `orthogonal`, `isometric`, `staggered`, \
        `hexagonal` and `oblique` but got `{}` instead", self.str_found))
    }
}

impl std::error::Error for OrientationParseError {}

impl FromStr for Orientation {
    type Err = OrientationParseError;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "orthogonal" => Ok(Orientation::Orthogonal),
            "isometric" => Ok(Orientation::Isometric),
            "staggered" => Ok(Orientation::Staggered),
            "hexagonal" => Ok(Orientation::Hexagonal),
            "oblique" => Ok(Orientation::Oblique),
            _ => Err(OrientationParseError {
                str_found: s.to_owned(),
            }),
        }
    }
}

impl fmt::Display for Orientation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Orientation::Orthogonal => write!(f, "orthogonal"),
            Orientation::Isometric => write!(f, "isometric"),
            Orientation::Staggered => write!(f, "staggered"),
            Orientation::Hexagonal => write!(f, "hexagonal"),
            Orientation::Oblique => write!(f, "oblique"),
        }
    }
}

/// A Tiled global tile ID.
///
/// These are used to identify tiles in a map. Since the map may have more than one tileset, an
/// unique mapping is required to convert the tiles' local tileset ID to one which will work nicely
/// even if there is more than one tileset.
///
/// Tiled also treats GID 0 as empty space, which means that the first tileset in the map will have
/// a starting GID of 1.
///
/// See also: <https://doc.mapeditor.org/en/latest/reference/global-tile-ids/>
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Gid(pub u32);

impl Gid {
    // The top four bits are reserved for placement transforms in TMX.
    pub const ID_MASK: u32 = 0x0fff_ffff;

    /// The GID representing an empty tile in the map.
    #[allow(dead_code)]
    pub const EMPTY: Gid = Gid(0);
}
