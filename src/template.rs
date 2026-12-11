#[cfg(feature = "xml")]
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(feature = "xml")]
use quick_xml::Reader;

#[cfg(feature = "xml")]
use crate::{
    EmbeddedParseResultType, MapTilesetGid,
    parse::xml::util::{XmlElement, parse_root_element, parse_tag},
};
use crate::{Error, ObjectData, ResourceCache, ResourceReader, Result, Tileset};

/// A template, consisting of an object and a tileset
///
/// Templates define a tileset and object data to use for an object that can be shared between multiple objects and
/// maps.
#[derive(Clone, Debug)]
pub struct Template {
    /// The path first used in a [`ResourceReader`] to load this template.
    pub source: PathBuf,
    /// The tileset this template contains a reference to
    pub tileset: Option<Arc<Tileset>>,
    /// The object data for this template
    pub object: ObjectData,
}

impl Template {
    pub(crate) fn load(
        path: &Path,
        reader: &mut impl ResourceReader,
        cache: &mut impl ResourceCache,
    ) -> Result<Arc<Self>> {
        if let Some(template) = cache.get_template(path) {
            return Ok(template);
        }
        let template = Self::parse_template(path, reader, cache)?;
        cache.insert_template(path, template.clone());
        Ok(template)
    }

    pub(crate) fn parse_template(
        path: &Path,
        reader: &mut impl ResourceReader,
        cache: &mut impl ResourceCache,
    ) -> Result<Arc<Template>> {
        #[cfg(not(any(feature = "json", feature = "xml")))]
        let _ = (reader, cache);
        if crate::parse::is_json(path, "tj") {
            #[cfg(feature = "json")]
            return crate::parse::json::parse_template(path, reader, cache);
            #[cfg(not(feature = "json"))]
            return Err(Error::JsonFeatureDisabled);
        }
        #[cfg(feature = "xml")]
        return Self::parse_xml(path, reader, cache);
        #[cfg(not(feature = "xml"))]
        Err(Error::XmlFeatureDisabled)
    }

    #[cfg(feature = "xml")]
    fn parse_xml(
        path: &Path,
        reader: &mut impl ResourceReader,
        cache: &mut impl ResourceCache,
    ) -> Result<Arc<Template>> {
        let file = reader
            .read_from(path)
            .map_err(|err| Error::ResourceLoadingError {
                path: path.to_owned(),
                err: Box::new(err),
            })?;

        let mut template_parser = Reader::from_reader(BufReader::new(file));
        parse_root_element(&mut template_parser, b"template", |elem| {
            Self::parse_external_template(elem, path, reader, cache)
        })
    }

    #[cfg(feature = "xml")]
    fn parse_external_template<R: std::io::BufRead>(
        elem: XmlElement<'_, R>,
        template_path: &Path,
        reader: &mut impl ResourceReader,
        cache: &mut impl ResourceCache,
    ) -> Result<Arc<Template>> {
        let mut object = Option::None;
        let mut tileset = None;
        let mut tileset_gid: Vec<MapTilesetGid> = vec![];

        parse_tag!(elem, {
            "object" => |elem| {
                object = Some(ObjectData::new(elem, Some(&tileset_gid), tileset.clone(), template_path.parent().ok_or(Error::PathIsNotFile)?, reader, cache)?);
                Ok(())
            },
            "tileset" => |elem| {
                let res = Tileset::parse_xml_in_map(elem, template_path, reader, cache)?;
                match res.result_type {
                    EmbeddedParseResultType::ExternalReference { tileset_path } => {
                        tileset = Some(crate::parse::external_tileset(&tileset_path, reader, cache)?);
                    }
                    EmbeddedParseResultType::Embedded { tileset: embedded_tileset } => {
                        tileset = Some(Arc::new(*embedded_tileset));
                    },
                };
                tileset_gid.push(MapTilesetGid {
                    tileset: tileset.clone().unwrap(),
                    first_gid: res.first_gid,
                });
                Ok(())
            },
        });

        let object = object.ok_or(Error::TemplateHasNoObject)?;

        Ok(Arc::new(Template {
            source: template_path.to_owned(),
            tileset,
            object,
        }))
    }
}
