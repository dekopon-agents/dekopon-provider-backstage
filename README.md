# Backstage provider for Dekopon

`backstage` gives agents read-only access to your Backstage knowledge base: semantic retrieval over TechDocs, keyword search, a listing of every doc, whole doc pages and the software catalog. Each capability is one `POST <baseUrl>/api/<plugin>/.backstage/actions/v1/actions/<plugin>:<action>/invoke` with the input as the JSON body; stdout is the action's unwrapped `output` followed by a newline. The guest sets no `Authorization` header: the broker signs a per-call token for the route.

| capability | command | action |
|---|---|---|
| `backstage.retrieve` | `backstage retrieve QUERY… [--limit N] [--entity REF]` | `knowledge-rag:retrieve` |
| `backstage.search` | `backstage search TERM… [--type T]… [--filter K=V]… [--cursor C]` | `knowledge:search` |
| `backstage.list_docs` | `backstage list-docs [REF] [--under FOLDER] [--match TEXT]` | `knowledge:list-docs` |
| `backstage.read_doc` | `backstage read-doc REF [PATH]` | `knowledge:read-doc` |
| `backstage.get_entity` | `backstage get-entity REF` | `knowledge:get-entity` |
| `backstage.find_entities` | `backstage find-entities [--filter K=V]… [--filter-json JSON] [--text T] [--field F]… [--limit N] [--cursor C]` | `knowledge:find-entities` |

All six are `ReadOnly`, `Low` risk. Backstage validates the input; a 400 fails as `invalid-input`, 401 `unauthorized`, 403 `forbidden`, 404 `not-found`, 429 `rate-limited`, anything else `upstream-error`, each carrying Backstage's error message. The embedded [backstage-knowledge skill](skills/backstage-knowledge/SKILL.md) teaches the flow: retrieve first, list the docs to survey them, read the hits whole, search for exact strings, the catalog for owners and systems.

## Operator contract

Set the required `providerSettings.backstage.baseUrl` to your Backstage URL, for example `https://backstage.example.test`. Match the host in the HTTP grant with `allowedHosts: [backstage.example.test]`, `allowedMethods: [POST]`, `maxRequests: 1`. Bind the route's `signedJwt` control credential with operation `backstage.bedrock` for the `/api/knowledge-rag/` prefix and `backstage.read` for `/api/knowledge/`.

## Local validation

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown --lib -- -D warnings
cargo deny --all-features check bans licenses sources advisories
../provider-workflows/build.sh
DEKOPON_PROVIDER_COMPONENT="$PWD/backstage-provider.wasm" cargo test --locked
```

Native tests script each action's HTTP exchange and assert path, body and unwrapped output; component tests run the built Wasm under the real broker host. No test reaches Backstage.
