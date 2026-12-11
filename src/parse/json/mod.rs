use std::{fmt, io::BufReader, path::Path, sync::Arc};

use serde::{Deserialize, Deserializer, de::DeserializeOwned};

use crate::{
    Color, DrawOrder, Error, FillMode, Gid, Map, MapTilesetGid, ObjectAlignment, Orientation,
    Properties, RenderOrder, ResourceCache, ResourceReader, Result, StaggerAxis, StaggerIndex,
    Template, TileRenderSize, Tileset,
};

mod layer;
mod object;
mod properties;
mod tileset;

use layer::Layer;
use object::Object;
pub(crate) use properties::properties;
use tileset::TilesetFile;
pub(crate) use tileset::{representative_tile, wang_tiles};

struct Context<'a, R, C> {
    path: &'a Path,
    reader: &'a mut R,
    cache: &'a mut C,
}

impl<R, C> Context<'_, R, C> {
    fn directory(&self) -> Result<&Path> {
        self.path.parent().ok_or(Error::PathIsNotFile)
    }
}

fn read<T: DeserializeOwned>(path: &Path, reader: &mut impl ResourceReader) -> Result<T> {
    let stream = reader
        .read_from(path)
        .map_err(|err| Error::ResourceLoadingError {
            path: path.to_owned(),
            err: Box::new(err),
        })?;
    serde_json::from_reader(BufReader::new(stream)).map_err(Error::JsonDecodingError)
}

// These names are identical in JSON and XML. Use the same vocabulary for both.
macro_rules! deserialize_from_str {
    ($($ty:ty),*) => {$(
        impl<'de> Deserialize<'de> for $ty {
            fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
                let s = String::deserialize(d)?;
                s.parse().map_err(|_| serde::de::Error::custom(format_args!(
                    "invalid {}: {s}", stringify!($ty)
                )))
            }
        }
    )*};
}
deserialize_from_str!(
    Orientation,
    RenderOrder,
    StaggerAxis,
    StaggerIndex,
    Color,
    ObjectAlignment,
    TileRenderSize,
    FillMode,
    DrawOrder
);

fn one() -> f32 {
    1.0
}
fn yes() -> bool {
    true
}

#[derive(Deserialize)]
enum MapKind {
    #[serde(rename = "map")]
    Map,
}

#[derive(Deserialize)]
struct MapFile {
    #[serde(rename = "type")]
    _kind: Option<MapKind>,
    version: Version,
    orientation: Orientation,
    width: u32,
    height: u32,
    tilewidth: u32,
    tileheight: u32,
    #[serde(default)]
    renderorder: RenderOrder,
    #[serde(default)]
    infinite: bool,
    hexsidelength: Option<i32>,
    #[serde(default)]
    staggeraxis: StaggerAxis,
    #[serde(default)]
    staggerindex: StaggerIndex,
    #[serde(default)]
    skewx: i32,
    #[serde(default)]
    skewy: i32,
    #[serde(default)]
    parallaxoriginx: f32,
    #[serde(default)]
    parallaxoriginy: f32,
    backgroundcolor: Option<Color>,
    #[serde(default)]
    class: String,
    #[serde(default, deserialize_with = "properties")]
    properties: Properties,
    #[serde(default)]
    tilesets: Vec<TilesetRef>,
    layers: Vec<Layer>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Version {
    String(String),
    Number(serde_json::Number),
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::String(s) => f.write_str(s),
            Self::Number(n) => n.fmt(f),
        }
    }
}

#[derive(Deserialize)]
struct TilesetRef {
    firstgid: u32,
    #[serde(flatten)]
    body: TilesetBody,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TilesetBody {
    External { source: String },
    Embedded(Box<TilesetFile>),
}

impl TilesetRef {
    fn resolve(
        self,
        ctx: &mut Context<'_, impl ResourceReader, impl ResourceCache>,
    ) -> Result<MapTilesetGid> {
        let tileset = match self.body {
            TilesetBody::External { source } => {
                let path = ctx.directory()?.join(source);
                super::external_tileset(&path, ctx.reader, ctx.cache)?
            }
            TilesetBody::Embedded(ts) => Arc::new(ts.resolve(ctx)?),
        };
        Ok(MapTilesetGid {
            first_gid: Gid(self.firstgid),
            tileset,
        })
    }
}

pub(crate) fn parse_map(
    path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Map> {
    let map: MapFile = read(path, reader)?;
    let mut ctx = Context {
        path,
        reader,
        cache,
    };
    let tilesets = map
        .tilesets
        .into_iter()
        .map(|t| t.resolve(&mut ctx))
        .collect::<Result<Vec<_>>>()?;
    let layers = map
        .layers
        .into_iter()
        .map(|l| l.resolve(&mut ctx, &tilesets, map.infinite))
        .collect::<Result<_>>()?;
    let (tilesets, tileset_first_gids) = tilesets
        .into_iter()
        .map(|t| (t.tileset, t.first_gid))
        .unzip();
    Ok(Map {
        version: map.version.to_string(),
        source: path.to_owned(),
        orientation: map.orientation,
        render_order: map.renderorder,
        width: map.width,
        height: map.height,
        tile_width: map.tilewidth,
        tile_height: map.tileheight,
        skew_x: map.skewx,
        skew_y: map.skewy,
        parallax_origin_x: map.parallaxoriginx,
        parallax_origin_y: map.parallaxoriginy,
        hex_side_length: map.hexsidelength,
        stagger_axis: map.staggeraxis,
        stagger_index: map.staggerindex,
        layers,
        tilesets,
        tileset_first_gids,
        properties: map.properties,
        background_color: map.backgroundcolor,
        infinite: map.infinite,
        user_type: map.class,
    })
}

pub(crate) fn parse_tileset(
    path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Tileset> {
    read::<TilesetFile>(path, reader)?.resolve(&mut Context {
        path,
        reader,
        cache,
    })
}

pub(crate) fn parse_template(
    path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Arc<Template>> {
    #[derive(Deserialize)]
    struct TemplateFile {
        tileset: Option<TilesetRef>,
        object: Object,
    }
    let file: TemplateFile = read(path, reader)?;
    let mut ctx = Context {
        path,
        reader,
        cache,
    };
    let ts = file.tileset.map(|t| t.resolve(&mut ctx)).transpose()?;
    let tileset = ts.as_ref().map(|t| t.tileset.clone());
    let object = file
        .object
        .resolve(&mut ctx, ts.as_slice(), tileset.clone())?;
    Ok(Arc::new(Template {
        source: path.to_owned(),
        tileset,
        object,
    }))
}
