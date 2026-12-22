use std::{path::Path, sync::Arc};

use crate::{Map, ResourceCache, ResourceReader, Result, Template, Tileset};

#[cfg(feature = "json")]
pub(crate) mod json;
#[cfg(feature = "xml")]
pub mod xml;

#[cfg(not(feature = "json"))]
mod json {
    use super::*;

    pub(super) use disabled as parse_map;
    pub(super) use disabled as parse_template;
    pub(super) use disabled as parse_tileset;

    pub(super) fn disabled<T>(
        _: &Path,
        _: &mut impl ResourceReader,
        _: &mut impl ResourceCache,
    ) -> Result<T> {
        Err(crate::Error::JsonFeatureDisabled)
    }
}

#[cfg(not(feature = "xml"))]
mod xml {
    use super::*;

    pub(super) use disabled as parse_map;
    pub(super) use disabled as parse_template;
    pub(super) use disabled as parse_tileset;

    pub(super) fn disabled<T>(
        _: &Path,
        _: &mut impl ResourceReader,
        _: &mut impl ResourceCache,
    ) -> Result<T> {
        Err(crate::Error::XmlFeatureDisabled)
    }
}

fn is_json(path: &Path, extension: &str) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension) || ext.eq_ignore_ascii_case("json"))
}

pub(crate) fn parse_map(
    path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Map> {
    if is_json(path, "tmj") {
        json::parse_map(path, reader, cache)
    } else {
        xml::parse_map(path, reader, cache)
    }
}

pub(crate) fn parse_tileset(
    path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Tileset> {
    if is_json(path, "tsj") {
        json::parse_tileset(path, reader, cache)
    } else {
        xml::parse_tileset(path, reader, cache)
    }
}

pub(crate) fn parse_template(
    path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Arc<Template>> {
    if is_json(path, "tj") {
        json::parse_template(path, reader, cache)
    } else {
        xml::parse_template(path, reader, cache)
    }
}

pub(crate) fn external_tileset(
    path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Arc<Tileset>> {
    if let Some(tileset) = cache.get_tileset(path) {
        return Ok(tileset);
    }
    let tileset = Arc::new(parse_tileset(path, reader, cache)?);
    cache.insert_tileset(path, tileset.clone());
    Ok(tileset)
}
