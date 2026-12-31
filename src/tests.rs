use super::*;
use dekopon_provider_sdk::provider::Failure;
use dekopon_provider_sdk::{CommandRunOutcome, provider};
use dekopon_provider_sdk_testkit::{HttpScript, Native};
use serde_json::json;

fn proposal(args: &[&str]) -> (String, Value) {
    let argv: Vec<_> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let CommandRunOutcome::Proposed {
        capability,
        input,
        secret_use,
    } = provider::command::<Backstage>(&argv, false)
    else {
        panic!("expected a proposal for {args:?}")
    };
    assert!(secret_use.is_none());
    (capability.as_str().to_owned(), input)
}

fn reply(status: u16, body: Value) -> Response {
    Response {
        status,
        headers: vec![Header::text("content-type", "application/json").unwrap()],
        body: serde_json::to_vec(&body).unwrap(),
    }
}

fn configured() -> Native<Backstage> {
    Native::<Backstage>::new().settings(json!({"baseUrl":"https://backstage.example.test/proxy/"}))
}

fn scripted(response: Response) -> Native<Backstage> {
    configured().http(HttpScript::new("backstage.example.test", "POST", response))
}

#[test]
fn manifest_declares_six_read_only_low_risk_capabilities() {
    let manifest = provider::manifest::<Backstage>().unwrap();
    assert_eq!(manifest.id.as_str(), "backstage");
    assert_eq!(manifest.command_words, ["backstage"]);
    assert_eq!(
        manifest
            .capabilities
            .iter()
            .map(|capability| capability.id.as_str())
            .collect::<Vec<_>>(),
        [
            "backstage.retrieve",
            "backstage.search",
            "backstage.list_docs",
            "backstage.read_doc",
            "backstage.get_entity",
            "backstage.find_entities"
        ]
    );
    for capability in &manifest.capabilities {
        assert_eq!(capability.effect, EffectKind::ReadOnly);
        assert_eq!(capability.risk, RiskLevel::Low);
        assert_eq!(capability.input_schema["additionalProperties"], false);
    }
}

#[test]
fn each_capability_posts_its_action_and_prints_the_unwrapped_output() {
    for (capability, input, path, output) in [
        (
            "backstage.retrieve",
            json!({"query":"how do we deploy orchard","limit":3,"entity":"component:default/orchard-web"}),
            "/api/knowledge-rag/.backstage/actions/v1/actions/knowledge-rag:retrieve/invoke",
            json!({"results":[{"score":0.82,"text":"Deploys go through Argo.","entity":"component:default/orchard-web","path":"guides/deploy.md","url":"https://backstage.example.test/docs/default/component/orchard-web/guides/deploy","location":"s3://example-orchard-techdocs/_source/component/orchard-web/guides/deploy.md"}]}),
        ),
        (
            "backstage.search",
            json!({"term":"PG::ConnectionBad","types":["techdocs"],"filters":{"kind":"component","name":["orchard-web","orchard-api"]},"cursor":"c2"}),
            "/api/knowledge/.backstage/actions/v1/actions/knowledge:search/invoke",
            json!({"results":[{"type":"techdocs","title":"Database errors","text":"PG::ConnectionBad means…","location":"/docs/default/component/orchard-web/db","url":"https://backstage.example.test/docs/default/component/orchard-web/db","rank":1}],"nextCursor":"c3"}),
        ),
        (
            "backstage.list_docs",
            json!({"entity":"component:default/orchard-web","folder":"guides","match":"deploy"}),
            "/api/knowledge/.backstage/actions/v1/actions/knowledge:list-docs/invoke",
            json!({"docs":[{"entity":"component:default/orchard-web","path":"guides/deploy.md","url":"https://backstage.example.test/docs/default/component/orchard-web/guides/deploy","size":5120}],"total":1}),
        ),
        (
            "backstage.read_doc",
            json!({"entity":"component:default/orchard-web","path":"guides/deploy.md"}),
            "/api/knowledge/.backstage/actions/v1/actions/knowledge:read-doc/invoke",
            json!({"entity":"component:default/orchard-web","path":"guides/deploy.md","markdown":"# Deploy\n\nMerge, then sync.\n"}),
        ),
        (
            "backstage.read_doc",
            json!({"entity":"component:default/orchard-web"}),
            "/api/knowledge/.backstage/actions/v1/actions/knowledge:read-doc/invoke",
            json!({"entity":"component:default/orchard-web","pages":["index.md","guides/deploy.md"]}),
        ),
        (
            "backstage.get_entity",
            json!({"entity":"group:default/platform"}),
            "/api/knowledge/.backstage/actions/v1/actions/knowledge:get-entity/invoke",
            json!({"entity":{"apiVersion":"backstage.io/v1alpha1","kind":"Group","metadata":{"name":"platform","namespace":"default"},"spec":{"type":"team","children":[]}}}),
        ),
        (
            "backstage.find_entities",
            json!({"filter":[{"kind":"component","spec.owner":"group:default/platform"},{"kind":"api"}],"text":"orchard","fields":["metadata.name"],"limit":50,"cursor":"n1"}),
            "/api/knowledge/.backstage/actions/v1/actions/knowledge:find-entities/invoke",
            json!({"entities":[{"metadata":{"name":"orchard-web"}}],"totalItems":1}),
        ),
    ] {
        let native = scripted(reply(200, json!({ "output": output })));
        let run = native.call(capability, &input.to_string());
        assert_eq!(run.status, 0, "{capability}: {}", run.stderr);
        assert!(run.stderr.is_empty());
        assert_eq!(
            serde_json::from_slice::<Value>(&run.stdout).unwrap(),
            output
        );
        assert!(run.stdout.ends_with(b"\n"));
        let sent = native.requests();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].method, "POST");
        assert_eq!(
            sent[0].uri,
            format!("https://backstage.example.test/proxy{path}")
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&sent[0].body).unwrap(),
            input
        );
        assert_eq!(
            sent[0]
                .headers
                .iter()
                .map(|header| (header.name.as_str(), header.value.as_slice()))
                .collect::<Vec<_>>(),
            [
                ("content-type", b"application/json".as_slice()),
                ("accept", b"application/json".as_slice())
            ]
        );
    }
}

#[test]
fn verbs_propose_the_capability_inputs() {
    for (args, capability, input) in [
        (
            vec!["retrieve", "how", "do", "we", "deploy"],
            "backstage.retrieve",
            json!({"query":"how do we deploy"}),
        ),
        (
            vec![
                "retrieve",
                "deploy",
                "--limit",
                "12",
                "--entity",
                "component:default/orchard-web",
            ],
            "backstage.retrieve",
            json!({"query":"deploy","limit":12,"entity":"component:default/orchard-web"}),
        ),
        (
            vec![
                "search",
                "PG::ConnectionBad",
                "--type",
                "software-catalog",
                "--filter",
                "kind=component",
                "--filter",
                "name=orchard-web",
                "--filter",
                "name=orchard-api",
                "--cursor",
                "c2",
            ],
            "backstage.search",
            json!({"term":"PG::ConnectionBad","types":["software-catalog"],"filters":{"kind":"component","name":["orchard-web","orchard-api"]},"cursor":"c2"}),
        ),
        (vec!["list-docs"], "backstage.list_docs", json!({})),
        (
            vec![
                "list-docs",
                "component:default/orchard-web",
                "--under",
                "guides/",
                "--match",
                "deploy",
            ],
            "backstage.list_docs",
            json!({"entity":"component:default/orchard-web","folder":"guides/","match":"deploy"}),
        ),
        (
            vec![
                "read-doc",
                "component:default/orchard-web",
                "guides/deploy.md",
            ],
            "backstage.read_doc",
            json!({"entity":"component:default/orchard-web","path":"guides/deploy.md"}),
        ),
        (
            vec!["read-doc", "component:default/orchard-web"],
            "backstage.read_doc",
            json!({"entity":"component:default/orchard-web"}),
        ),
        (
            vec!["get-entity", "group:default/platform"],
            "backstage.get_entity",
            json!({"entity":"group:default/platform"}),
        ),
        (
            vec![
                "find-entities",
                "--filter",
                "kind=component",
                "--filter",
                "spec.owner=group:default/platform",
                "--field",
                "metadata.name",
                "--limit",
                "100",
            ],
            "backstage.find_entities",
            json!({"filter":{"kind":"component","spec.owner":"group:default/platform"},"fields":["metadata.name"],"limit":100}),
        ),
        (
            vec![
                "find-entities",
                "--filter-json",
                r#"[{"kind":"component"},{"kind":"api"}]"#,
                "--text",
                "orchard",
            ],
            "backstage.find_entities",
            json!({"filter":[{"kind":"component"},{"kind":"api"}],"text":"orchard"}),
        ),
        (vec!["find-entities"], "backstage.find_entities", json!({})),
    ] {
        assert_eq!(proposal(&args), (capability.to_owned(), input), "{args:?}");
    }
}

#[test]
fn malformed_verbs_fail_as_usage_without_a_proposal() {
    for args in [
        vec!["retrieve"],
        vec!["retrieve", "q", "--limit", "26"],
        vec!["find-entities", "--limit", "0"],
        vec!["search", "q", "--type", "groups"],
        vec!["search", "q", "--filter", "kind"],
        vec!["find-entities", "--filter-json", "{\"kind\":1}"],
        vec![
            "find-entities",
            "--filter",
            "kind=api",
            "--filter-json",
            "{}",
        ],
        vec!["read-doc"],
        vec!["scaffold", "template:default/x"],
    ] {
        let argv: Vec<_> = args.iter().map(|arg| (*arg).to_owned()).collect();
        assert!(
            !matches!(
                provider::command::<Backstage>(&argv, false),
                CommandRunOutcome::Proposed { .. }
            ),
            "{args:?}"
        );
    }
}

#[test]
fn unknown_fields_never_reach_backstage() {
    for (capability, input) in [
        ("backstage.retrieve", json!({"query":"q","topK":3})),
        ("backstage.search", json!({"term":"q","types":["groups"]})),
        ("backstage.list_docs", json!({"pathPrefix":"guides"})),
        ("backstage.read_doc", json!({"path":"index.md"})),
        (
            "backstage.get_entity",
            json!({"entityRef":"component:default/x"}),
        ),
        ("backstage.find_entities", json!({"filter":{"kind":3}})),
    ] {
        let native = configured();
        let run = native.call(capability, &input.to_string());
        assert_ne!(run.status, 0, "{capability}");
        assert!(run.stdout.is_empty());
        assert!(native.requests().is_empty());
    }
}

#[test]
fn backstage_errors_map_to_named_failures_with_its_message() {
    for (status, body, code, text) in [
        (
            400,
            json!({"error":{"name":"InputError","message":"query must NOT have more than 1000 characters"},"response":{"statusCode":400}}),
            "invalid-input",
            "backstage rejected the input; correct the fields and retry (400: query must NOT have more than 1000 characters)",
        ),
        (
            401,
            json!({"error":{"name":"AuthenticationError","message":"Illegal token"}}),
            "unauthorized",
            "backstage refused the broker's signed token for this route; retrying will not help (401: Illegal token)",
        ),
        (
            403,
            json!({"error":{"name":"NotAllowedError","message":""}}),
            "forbidden",
            "backstage does not allow this route to call this action (403)",
        ),
        (
            404,
            json!({"error":{"name":"NotFoundError","message":"No page guides/x.md for component:default/orchard-web"}}),
            "not-found",
            "backstage found nothing at that reference; check the entity and path against a list_docs or retrieve result (404: No page guides/x.md for component:default/orchard-web)",
        ),
        (
            502,
            json!("<html>bad gateway</html>"),
            "upstream-error",
            "backstage failed to answer; retry later (502)",
        ),
    ] {
        let bytes = serde_json::to_vec(&body).unwrap();
        assert_eq!(error::status(status, &bytes).code().as_str(), code);
        let native = scripted(reply(status, body));
        let run = native.call(
            "backstage.read_doc",
            &json!({"entity":"component:default/orchard-web","path":"guides/x.md"}).to_string(),
        );
        assert_eq!(run.status, if status == 400 { 2 } else { 1 });
        assert!(run.stdout.is_empty());
        assert_eq!(run.stderr.trim_end(), text);
        assert_eq!(native.requests().len(), 1);
    }
}

#[test]
fn an_answer_without_output_is_an_invalid_response() {
    for body in [json!({"results":[]}), json!(null)] {
        let native = scripted(reply(200, body));
        let run = native.call(
            "backstage.get_entity",
            &json!({"entity":"component:default/orchard-web"}).to_string(),
        );
        assert_ne!(run.status, 0);
        assert!(run.stdout.is_empty());
        assert_eq!(
            run.stderr.trim_end(),
            "backstage: the action answered without an {\"output\": …} JSON body"
        );
    }
}

#[test]
fn omitted_and_empty_settings_require_base_url_before_http() {
    for native in [
        Native::<Backstage>::new(),
        Native::<Backstage>::new().settings(json!({})),
    ] {
        let run = native.call("backstage.list_docs", "{}");
        assert_ne!(run.status, 0);
        assert!(run.stdout.is_empty());
        assert!(native.requests().is_empty());
        assert_eq!(
            run.stderr.trim_end(),
            "backstage: Set providerSettings.backstage.baseUrl to your Backstage URL"
        );
    }
}
