use std::{path::Path, sync::Arc};

use crate::{Map, ResourceCache, ResourceReader, Result, Tileset};

#[cfg(feature = "json")]
pub(crate) mod json;
#[cfg(feature = "xml")]
pub mod xml;

pub(crate) fn is_json(path: &Path, extension: &str) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension) || ext.eq_ignore_ascii_case("json"))
}

pub(crate) fn parse_map(
    path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Map> {
    #[cfg(not(any(feature = "json", feature = "xml")))]
    let _ = (reader, cache);
    if is_json(path, "tmj") {
        #[cfg(feature = "json")]
        return json::parse_map(path, reader, cache);
        #[cfg(not(feature = "json"))]
        return Err(crate::Error::JsonFeatureDisabled);
    }
    #[cfg(feature = "xml")]
    return xml::parse_map(path, reader, cache);
    #[cfg(not(feature = "xml"))]
    Err(crate::Error::XmlFeatureDisabled)
}

pub(crate) fn parse_tileset(
    path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Tileset> {
    #[cfg(not(any(feature = "json", feature = "xml")))]
    let _ = (reader, cache);
    if is_json(path, "tsj") {
        #[cfg(feature = "json")]
        return json::parse_tileset(path, reader, cache);
        #[cfg(not(feature = "json"))]
        return Err(crate::Error::JsonFeatureDisabled);
    }
    #[cfg(feature = "xml")]
    return xml::parse_tileset(path, reader, cache);
    #[cfg(not(feature = "xml"))]
    Err(crate::Error::XmlFeatureDisabled)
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
