use dekopon_backstage_provider::Backstage;
use dekopon_provider_sdk::provider::{self, Response};
use dekopon_provider_sdk_testkit::{Harness, HttpScript, conformance};
use serde_json::{Value, json};
use std::path::PathBuf;

fn component() -> PathBuf {
    std::env::var_os("DEKOPON_PROVIDER_COMPONENT")
        .expect("build component and set DEKOPON_PROVIDER_COMPONENT")
        .into()
}

const CALLS: [(&str, &str); 6] = [
    ("backstage.retrieve", "knowledge-rag:retrieve"),
    ("backstage.search", "knowledge:search"),
    ("backstage.list_docs", "knowledge:list-docs"),
    ("backstage.read_doc", "knowledge:read-doc"),
    ("backstage.get_entity", "knowledge:get-entity"),
    ("backstage.find_entities", "knowledge:find-entities"),
];

fn input(capability: &str) -> Value {
    match capability {
        "backstage.retrieve" => json!({"query":"deploy rx","limit":2}),
        "backstage.search" => json!({"term":"rx-app","types":["software-catalog"]}),
        "backstage.list_docs" => json!({"match":"deploy"}),
        "backstage.read_doc" => json!({"entity":"component:default/rx-app","path":"index.md"}),
        "backstage.get_entity" => json!({"entity":"component:default/rx-app"}),
        _ => json!({"filter":{"kind":"component"},"limit":1}),
    }
}

#[test]
fn real_component_conforms_and_denies_ungranted_http() -> Result<(), Box<dyn std::error::Error>> {
    let path = component();
    conformance::<Backstage>(&path)?;
    for (capability, _) in CALLS {
        assert!(
            Harness::<Backstage>::get(&path)
                .call(capability, input(capability))
                .is_err(),
            "{capability} has no HTTP grant"
        );
    }
    assert_eq!(Harness::<Backstage>::compiled_identities(), 1);
    Ok(())
}

#[test]
fn real_component_invokes_each_action_once_and_unwraps_its_output()
-> Result<(), Box<dyn std::error::Error>> {
    for (capability, action) in CALLS {
        let output = json!({"capability": capability, "results": []});
        let run = Harness::<Backstage>::get(component()).http(HttpScript::new(
            "localhost",
            "POST",
            Response {
                status: 200,
                headers: vec![],
                body: serde_json::to_vec(&json!({ "output": output }))?,
            },
        ));
        let origin = run.origin().expect("script origin").to_owned();
        let result = run
            .settings(json!({ "baseUrl": origin }))
            .call(capability, input(capability))?;
        assert_eq!(result.status, 0, "{capability}: {}", result.stderr);
        assert_eq!(result.http_calls.len(), 1);
        assert_eq!(serde_json::from_slice::<Value>(&result.stdout)?, output);
        let sent = result.http_request.expect("the request reached the script");
        let plugin = action.split(':').next().unwrap_or_default();
        assert_eq!(
            sent.uri,
            format!("{origin}/api/{plugin}/.backstage/actions/v1/actions/{action}/invoke")
        );
        assert!(
            !sent
                .headers
                .iter()
                .any(|header| header.name.eq_ignore_ascii_case("authorization"))
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&sent.body)?,
            input(capability)
        );
    }
    Ok(())
}

#[test]
fn real_component_rejects_invalid_settings_before_http() -> Result<(), Box<dyn std::error::Error>> {
    for settings in [
        json!({"baseUrl":"backstage.scientist.com"}),
        json!({"baseUrl":"https://backstage.scientist.com?x=1"}),
        json!({"baseUrl":null}),
        json!({"token":"x"}),
    ] {
        let run = Harness::<Backstage>::get(component())
            .settings(settings)
            .call("backstage.get_entity", input("backstage.get_entity"))?;
        assert_ne!(run.status, 0);
        assert!(run.stdout.is_empty());
        assert!(run.http_calls.is_empty());
    }
    Ok(())
}

#[test]
fn root_help_lists_the_verbs_and_the_retrieve_first_flow() {
    let dekopon_provider_sdk::CommandRunOutcome::Rendered {
        stdout,
        stderr,
        status,
    } = provider::command::<Backstage>(&["--help".to_owned()], false)
    else {
        panic!("--help renders");
    };
    assert_eq!(status, 0);
    assert!(stderr.is_empty(), "{stderr}");
    for verb in [
        "retrieve",
        "search",
        "list-docs",
        "read-doc",
        "get-entity",
        "find-entities",
    ] {
        assert!(stdout.contains(verb), "{stdout}");
    }
    assert!(stdout.contains("Start with retrieve"), "{stdout}");
}
