mod commands;
mod error;
mod input;

dekopon_provider_sdk::skills!("backstage-knowledge/SKILL.md");

use dekopon_provider_sdk::provider::endpoint::Base;
use dekopon_provider_sdk::provider::{
    Capability, Header, Http, HttpError, Proposal, Provider, Request, Response, Settings, Stdout,
    Usage, method,
};
use dekopon_provider_sdk::{EffectKind, RiskLevel};
use error::ProviderError;
use input::{
    FindEntitiesInput, GetEntityInput, ListDocsInput, ReadDocInput, RetrieveInput, SearchInput,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Write;

const BACKSTAGE: Base = Base::from_static("https://backstage.scientist.com");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackstageSettings {
    #[serde(default = "default_base")]
    base_url: Base,
}

fn default_base() -> Base {
    BACKSTAGE
}

pub struct Backstage;
pub struct Retrieve;
pub struct Search;
pub struct ListDocs;
pub struct ReadDoc;
pub struct GetEntity;
pub struct FindEntities;

impl Provider for Backstage {
    const ID: &'static str = "backstage";
    const COMMAND_WORDS: &'static [&'static str] = &["backstage"];
    const DESCRIPTION: &'static str = "Read-only scientist.com knowledge base in Backstage: semantic TechDocs retrieval, keyword search, a listing of every doc, whole doc pages and the software catalog";
    type Args = commands::Args;
    type Capabilities = (Retrieve, Search, ListDocs, ReadDoc, GetEntity, FindEntities);

    fn propose(args: Self::Args, stdin_piped: bool) -> Result<Proposal<Self>, Usage> {
        commands::propose(args, stdin_piped)
    }
}

macro_rules! capability {
    ($kind:ident, $name:literal, $plugin:literal, $action:literal, $input:ty, $description:literal) => {
        impl Capability for $kind {
            type Provider = Backstage;
            const NAME: &'static str = $name;
            const DESCRIPTION: &'static str = $description;
            const EFFECT: EffectKind = EffectKind::ReadOnly;
            const RISK: RiskLevel = RiskLevel::Low;
            type Input = $input;
            type Needs = (Settings<BackstageSettings>, Http);
            type Error = ProviderError;

            fn run(
                input: Self::Input,
                (settings, http): Self::Needs,
                out: &mut Stdout,
            ) -> Result<(), ProviderError> {
                let base = settings.into_inner().base_url;
                let output = invoke($plugin, $action, &input, &base, |request| {
                    http.send(request)
                })?;
                serde_json::to_writer(&mut *out, &output).map_err(|_| error::output_closed())?;
                out.write_all(b"\n").map_err(|_| error::output_closed())
            }
        }
    };
}

capability!(
    Retrieve,
    "retrieve",
    "knowledge-rag",
    "retrieve",
    RetrieveInput,
    "Start here for any question about scientist.com systems, services or practices: semantic search over every TechDocs page, returning the best-matching passages with their entity and path. Read a promising hit in full with read_doc using that entity and path."
);
capability!(
    Search,
    "search",
    "knowledge",
    "search",
    SearchInput,
    "Keyword search over TechDocs and the software catalog. Use it for exact names, identifiers and error strings that retrieve misses, or to find catalog entities by name; page with the returned nextCursor."
);
capability!(
    ListDocs,
    "list_docs",
    "knowledge",
    "list-docs",
    ListDocsInput,
    "List every TechDocs page with its entity, path, url, size in bytes and last-modified date; narrow by entity, folder or name. The whole knowledge base fits in one answer, so start here to survey, count or compare docs, and read pages with read_doc."
);
capability!(
    ReadDoc,
    "read_doc",
    "knowledge",
    "read-doc",
    ReadDocInput,
    "Read one TechDocs page as raw Markdown, by the entity and path a list_docs or retrieve result names. Without a path, list that entity's page paths."
);
capability!(
    GetEntity,
    "get_entity",
    "knowledge",
    "get-entity",
    GetEntityInput,
    "Fetch one software-catalog entity (component, API, system, group, user, resource) by its kind:namespace/name reference: owner, lifecycle, links, relations and annotations."
);
capability!(
    FindEntities,
    "find_entities",
    "knowledge",
    "find-entities",
    FindEntitiesInput,
    "List software-catalog entities matching a field filter such as {\"kind\": \"component\", \"spec.owner\": \"group:default/platform\"} and/or full text; page with the returned nextCursor."
);

#[allow(unsafe_code)]
mod export {
    dekopon_provider_sdk::export!(super::Backstage);
}

#[derive(Deserialize)]
struct Envelope {
    output: Value,
}

fn invoke(
    plugin: &str,
    action: &str,
    input: &impl Serialize,
    base: &Base,
    send: impl FnOnce(Request) -> Result<Response, HttpError>,
) -> Result<Value, ProviderError> {
    let uri = base
        .join(&format!(
            "/api/{plugin}/.backstage/actions/v1/actions/{plugin}:{action}/invoke"
        ))
        .map_err(|_| error::request_failed())?;
    let body = serde_json::to_vec(input).map_err(|_| error::request_failed())?;
    let request = Request::new(method::POST, uri)
        .and_then(|request| {
            Ok(request
                .with_header(Header::text("content-type", "application/json")?)
                .with_header(Header::text("accept", "application/json")?)
                .with_body(body))
        })
        .map_err(|_| error::request_failed())?;
    let response = send(request).map_err(|failure| error::transport(&failure))?;
    if response.status != 200 {
        return Err(error::status(response.status, &response.body));
    }
    serde_json::from_slice::<Envelope>(&response.body)
        .map(|envelope| envelope.output)
        .map_err(|_| error::invalid_response())
}

#[cfg(test)]
mod tests;
