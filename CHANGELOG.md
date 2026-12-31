# Changelog

## [0.3.0] - 2026-12-31

- ci: report component size on pull requests (#3)
- Release from main, without a pull request (#4)
- Require the Backstage URL and report missing component paths in tests (#5)

## [0.2.0] - Unreleased

- `backstage.list_docs` (`backstage list-docs [REF] [--under FOLDER] [--match TEXT]`) lists every TechDocs page with its size. Needs a Backstage that serves `knowledge:list-docs`, and a grant for the new capability.

## [0.1.0] - 2026-12-18

- Read-only `backstage.retrieve`, `backstage.search`, `backstage.read_doc`, `backstage.get_entity` and `backstage.find_entities` over Backstage actions, with the embedded `backstage-knowledge` skill.
