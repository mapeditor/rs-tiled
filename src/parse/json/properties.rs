use serde::{Deserialize, Deserializer, de::Error};
use serde_json::{Value, from_value};

use crate::{Properties, PropertyValue, properties::UNSET_COLOR};

#[derive(Deserialize)]
struct Property {
    name: String,
    #[serde(flatten)]
    value: TypedValue,
}

#[derive(Deserialize)]
struct TypedValue {
    #[serde(rename = "type", default)]
    kind: Kind,
    #[serde(default)]
    propertytype: String,
    value: Value,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    #[default]
    String,
    Bool,
    Int,
    Float,
    Color,
    File,
    Object,
    List,
    Class,
}

impl TypedValue {
    fn resolve(self) -> serde_json::Result<PropertyValue> {
        use PropertyValue::*;
        let value = self.value;
        Ok(match self.kind {
            Kind::Bool => BoolValue(from_value(value)?),
            Kind::Int => IntValue(from_value(value)?),
            Kind::Float => FloatValue(from_value(value)?),
            Kind::String => StringValue(from_value(value)?),
            Kind::Color if value.as_str() == Some("") => ColorValue(UNSET_COLOR),
            Kind::Color => ColorValue(from_value(value)?),
            Kind::File => FileValue(from_value(value)?),
            Kind::Object => ObjectValue(from_value(value)?),
            Kind::List => ListValue(list(from_value(value)?)?),
            Kind::Class => ClassValue {
                property_type: self.propertytype,
                properties: members(from_value(value)?)?,
            },
        })
    }
}

// Tiled omits the declared types of class members from JSON. Without a
// project file we can preserve their values, but cannot distinguish e.g.
// a file property from a string or an object reference from an integer.
fn members(value: serde_json::Map<String, Value>) -> serde_json::Result<Properties> {
    value.into_iter().map(|(k, v)| Ok((k, infer(v)?))).collect()
}

fn list(items: Vec<TypedValue>) -> serde_json::Result<Vec<PropertyValue>> {
    items.into_iter().map(TypedValue::resolve).collect()
}

fn infer(value: Value) -> serde_json::Result<PropertyValue> {
    use PropertyValue::*;
    Ok(match value {
        Value::Bool(b) => BoolValue(b),
        Value::Number(n) if n.is_i64() || n.is_u64() => IntValue(i32::deserialize(n)?),
        Value::Number(n) => FloatValue(f32::deserialize(n)?),
        Value::String(s) => StringValue(s),
        Value::Object(obj) => ClassValue {
            property_type: String::new(),
            properties: members(obj)?,
        },
        Value::Array(_) => ListValue(list(from_value(value)?)?),
        Value::Null => return Err(serde_json::Error::custom("null class member")),
    })
}

pub(crate) fn properties<'de, D: Deserializer<'de>>(d: D) -> Result<Properties, D::Error> {
    Vec::<Property>::deserialize(d)?
        .into_iter()
        .map(|p| Ok((p.name, p.value.resolve().map_err(D::Error::custom)?)))
        .collect()
}
