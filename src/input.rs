use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

const ENTITY: &str = "Entity reference kind:namespace/name in lower case, e.g. component:default/orchard-web; copy it from a retrieve, search or catalog result";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RetrieveInput {
    #[schemars(
        length(min = 1, max = 1000),
        description = "The question or topic in natural language"
    )]
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        range(min = 1, max = 25),
        description = "Passages to return; default 8"
    )]
    pub limit: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Only this entity's docs, as kind:namespace/name, e.g. component:default/orchard-web"
    )]
    pub entity: Option<String>,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, clap::ValueEnum,
)]
#[serde(rename_all = "kebab-case")]
pub enum SearchType {
    Techdocs,
    SoftwareCatalog,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchInput {
    #[schemars(description = "Keywords, an exact name or an error string")]
    pub term: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Indexes to search; default both techdocs and software-catalog")]
    pub types: Option<Vec<SearchType>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Field filters on the hits, e.g. {\"kind\": \"component\"} or, for techdocs, {\"name\": \"orchard-web\"}"
    )]
    pub filters: Option<EntityFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "nextCursor from the previous page of the same search")]
    pub cursor: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListDocsInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Only this entity's pages, as kind:namespace/name, e.g. component:default/orchard-web"
    )]
    pub entity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Only pages inside this folder, at any depth, e.g. guides")]
    pub folder: Option<String>,
    #[serde(default, rename = "match", skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Only pages whose entity or path contains this text, ignoring case, e.g. deploy"
    )]
    pub matching: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadDocInput {
    #[schemars(description = ENTITY)]
    pub entity: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Page path under the entity's docs exactly as a hit returned it, e.g. guides/deploy.md; omit to list the entity's pages"
    )]
    pub path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetEntityInput {
    #[schemars(description = ENTITY)]
    pub entity: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Filters {
    All(EntityFilter),
    Any(Vec<EntityFilter>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FindEntitiesInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Catalog filter: an object whose fields must all match, e.g. {\"kind\": \"component\", \"spec.owner\": \"group:default/platform\"}, or a list of such objects of which any may match. A list value matches any of its strings."
    )]
    pub filter: Option<Filters>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Full-text term matched against entity fields")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Return only these entity fields, e.g. [\"metadata.name\", \"spec.owner\"]"
    )]
    pub fields: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        range(min = 1, max = 100),
        description = "Entities per page; default 25"
    )]
    pub limit: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "nextCursor from the previous page of the same query")]
    pub cursor: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FilterValue {
    One(String),
    Any(Vec<String>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EntityFilter(pub BTreeMap<String, FilterValue>);

impl JsonSchema for EntityFilter {
    fn schema_name() -> Cow<'static, str> {
        "EntityFilter".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "minProperties": 1,
            "patternProperties": {
                "^.+$": {
                    "anyOf": [
                        {"type": "string"},
                        {"type": "array", "items": {"type": "string"}, "minItems": 1}
                    ]
                }
            },
            "additionalProperties": false
        })
    }
}
