use crate::input::{EntityFilter, FilterValue, Filters, SearchType};
use crate::{
    Backstage, FindEntities, FindEntitiesInput, GetEntity, GetEntityInput, ListDocs, ListDocsInput,
    ReadDoc, ReadDocInput, Retrieve, RetrieveInput, Search, SearchInput,
};
use clap::{Args as ClapArgs, Parser, Subcommand};
use dekopon_provider_sdk::provider::{Proposal, Usage};
use std::collections::BTreeMap;

const FLOW: &str = "\
Start with retrieve, then read the best hits whole:
  backstage retrieve 'how do we deploy orchard-web to production'
  backstage read-doc component:default/orchard-web guides/deploy.md
Use list-docs to see what exists, whole or by component, folder or name:
  backstage list-docs
  backstage list-docs component:default/orchard-web --under guides
  backstage list-docs --match deploy
Use search for exact names and error strings, and the catalog for owners and systems:
  backstage search 'PG::ConnectionBad'
  backstage get-entity component:default/orchard-web
  backstage find-entities --filter kind=component --filter spec.owner=group:default/platform";

#[derive(Parser)]
#[command(
    name = "backstage",
    version,
    about = "Read-only Backstage knowledge base: TechDocs and the software catalog. One POST per command.",
    after_help = FLOW
)]
pub struct Args {
    #[command(subcommand)]
    verb: Verb,
}

#[derive(Subcommand)]
enum Verb {
    #[command(
        about = "Start here: semantic search over all TechDocs; each passage names its entity and path"
    )]
    Retrieve(RetrieveArgs),
    #[command(about = "Keyword search over TechDocs and the catalog, for exact names and strings")]
    Search(SearchArgs),
    #[command(about = "List every TechDocs page, or only one entity's, a folder's or a name's")]
    ListDocs(ListDocsArgs),
    #[command(about = "Read one TechDocs page as Markdown, or list an entity's pages")]
    ReadDoc(ReadDocArgs),
    #[command(about = "Fetch one catalog entity by its kind:namespace/name reference")]
    GetEntity(GetEntityArgs),
    #[command(about = "List catalog entities by field filter or full text")]
    FindEntities(FindEntitiesArgs),
}

#[derive(ClapArgs)]
struct RetrieveArgs {
    #[arg(
        value_name = "QUERY",
        required = true,
        help = "The question or topic; several words are joined with single spaces"
    )]
    query: Vec<String>,
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=25), help = "Passages to return, 1-25 (default 8)")]
    limit: Option<u8>,
    #[arg(
        long,
        value_name = "REF",
        help = "Only this entity's docs, e.g. component:default/orchard-web"
    )]
    entity: Option<String>,
}

#[derive(ClapArgs)]
struct SearchArgs {
    #[arg(
        value_name = "TERM",
        required = true,
        help = "Keywords; several words are joined with single spaces"
    )]
    term: Vec<String>,
    #[arg(
        long = "type",
        value_enum,
        help = "Search only this index; repeatable (default both)"
    )]
    types: Vec<SearchType>,
    #[arg(long, value_name = "KEY=VALUE", value_parser = pair, help = "Filter hits by a field; repeatable, a repeated key matches any of its values")]
    filter: Vec<(String, String)>,
    #[arg(long, help = "nextCursor from the previous page")]
    cursor: Option<String>,
}

#[derive(ClapArgs)]
struct ListDocsArgs {
    #[arg(
        value_name = "REF",
        help = "Only this entity's pages, e.g. component:default/orchard-web"
    )]
    entity: Option<String>,
    #[arg(
        long = "under",
        value_name = "FOLDER",
        help = "Only pages inside this folder, at any depth, e.g. guides"
    )]
    folder: Option<String>,
    #[arg(
        long = "match",
        value_name = "TEXT",
        help = "Only pages whose entity or path contains this text, ignoring case"
    )]
    matching: Option<String>,
}

#[derive(ClapArgs)]
struct ReadDocArgs {
    #[arg(
        value_name = "REF",
        help = "Entity reference, e.g. component:default/orchard-web"
    )]
    entity: String,
    #[arg(
        value_name = "PATH",
        help = "Page path as a hit returned it, e.g. guides/deploy.md; omit to list the pages"
    )]
    path: Option<String>,
}

#[derive(ClapArgs)]
struct GetEntityArgs {
    #[arg(
        value_name = "REF",
        help = "Entity reference, e.g. group:default/platform"
    )]
    entity: String,
}

#[derive(ClapArgs)]
struct FindEntitiesArgs {
    #[arg(long, value_name = "KEY=VALUE", value_parser = pair, help = "Match a field, e.g. kind=component or spec.owner=group:default/platform; repeatable, a repeated key matches any of its values")]
    filter: Vec<(String, String)>,
    #[arg(
        long,
        value_name = "JSON",
        conflicts_with = "filter",
        help = "The whole filter as JSON: an object, or a list of objects any of which may match"
    )]
    filter_json: Option<String>,
    #[arg(long, help = "Full-text term matched against entity fields")]
    text: Option<String>,
    #[arg(
        long = "field",
        value_name = "FIELD",
        help = "Return only this field, e.g. metadata.name; repeatable"
    )]
    fields: Vec<String>,
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=100), help = "Entities per page, 1-100 (default 25)")]
    limit: Option<u8>,
    #[arg(long, help = "nextCursor from the previous page")]
    cursor: Option<String>,
}

fn pair(text: &str) -> Result<(String, String), String> {
    match text.split_once('=') {
        Some((key, value)) if !key.is_empty() => Ok((key.to_owned(), value.to_owned())),
        _ => Err("expected KEY=VALUE".to_owned()),
    }
}

fn filter(pairs: Vec<(String, String)>) -> Option<EntityFilter> {
    let mut grouped = BTreeMap::<String, Vec<String>>::new();
    for (key, value) in pairs {
        grouped.entry(key).or_default().push(value);
    }
    (!grouped.is_empty()).then(|| {
        EntityFilter(
            grouped
                .into_iter()
                .map(|(key, mut values)| match values.len() {
                    1 => (key, FilterValue::One(values.remove(0))),
                    _ => (key, FilterValue::Any(values)),
                })
                .collect(),
        )
    })
}

fn nonempty<T>(values: Vec<T>) -> Option<Vec<T>> {
    (!values.is_empty()).then_some(values)
}

pub fn propose(args: Args, _stdin_piped: bool) -> Result<Proposal<Backstage>, Usage> {
    Ok(match args.verb {
        Verb::Retrieve(a) => Proposal::to::<Retrieve>(RetrieveInput {
            query: a.query.join(" "),
            limit: a.limit,
            entity: a.entity,
        }),
        Verb::Search(a) => Proposal::to::<Search>(SearchInput {
            term: a.term.join(" "),
            types: nonempty(a.types),
            filters: filter(a.filter),
            cursor: a.cursor,
        }),
        Verb::ListDocs(a) => Proposal::to::<ListDocs>(ListDocsInput {
            entity: a.entity,
            folder: a.folder,
            matching: a.matching,
        }),
        Verb::ReadDoc(a) => Proposal::to::<ReadDoc>(ReadDocInput {
            entity: a.entity,
            path: a.path,
        }),
        Verb::GetEntity(a) => Proposal::to::<GetEntity>(GetEntityInput { entity: a.entity }),
        Verb::FindEntities(a) => {
            let filter = match a.filter_json {
                Some(text) => Some(serde_json::from_str::<Filters>(&text).map_err(|_| {
                    Usage::new(
                        "--filter-json takes an object of string or string-list fields, or a list of such objects",
                    )
                })?),
                None => filter(a.filter).map(Filters::All),
            };
            Proposal::to::<FindEntities>(FindEntitiesInput {
                filter,
                text: a.text,
                fields: nonempty(a.fields),
                limit: a.limit,
                cursor: a.cursor,
            })
        }
    })
}
