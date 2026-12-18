use dekopon_backstage_provider::Backstage;
use dekopon_broker_host::skills;
use dekopon_core::ProviderId;
use dekopon_provider_sdk::{CommandRunOutcome, provider};

const SKILL: &str = include_str!("../skills/backstage-knowledge/SKILL.md");

#[test]
fn the_built_component_carries_the_skill_byte_for_byte() {
    let component = std::fs::read(
        std::env::var_os("DEKOPON_PROVIDER_COMPONENT")
            .expect("build component and set DEKOPON_PROVIDER_COMPONENT"),
    )
    .expect("component bytes");
    let id: ProviderId = "backstage".parse().expect("provider id");
    let files = skills::read(&id, &component).expect("skill sections");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "backstage-knowledge/SKILL.md");
    assert_eq!(files[0].bytes, SKILL.as_bytes());
}

#[test]
fn every_command_in_the_skill_proposes_a_capability() {
    let commands: Vec<_> = SKILL
        .lines()
        .filter_map(|line| line.strip_prefix("backstage "))
        .collect();
    assert_eq!(commands.len(), 6);
    for command in commands {
        let argv = shell_words(command);
        assert!(
            matches!(
                provider::command::<Backstage>(&argv, false),
                CommandRunOutcome::Proposed { .. }
            ),
            "{command}"
        );
    }
}

fn shell_words(command: &str) -> Vec<String> {
    command
        .split('\'')
        .enumerate()
        .flat_map(|(index, part)| {
            if index % 2 == 1 {
                vec![part.to_owned()]
            } else {
                part.split_whitespace().map(str::to_owned).collect()
            }
        })
        .collect()
}
