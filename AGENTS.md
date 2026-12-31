# Rules for the coding agent

Derived from the aPlay `AGENTS.md`. This repository has no specification yet; until there is one, `docs/UI-WISHES.md` and `docs/api.md` (a draft) are the reference. If something is unclear or contradicts itself, ask the owner before writing code.

## Language and tools
- Code, comments, commit messages, README: English. Short, simple sentences. The manual is English and German.
- The WebUI is one HTML file without dependencies, CDN or build step.
- Backend language and build tools: `TODO_` (not decided). If it becomes Rust like aPlay, pin MXL to a commit and add the aPlay checks (`cargo fmt`, `cargo clippy -D warnings`, `cargo test`).

## Workflow
- No push to `main`, no force-push, no deleting or moving tags. Every change goes through a branch and a pull request.
- Merge only with green CI. No tag or release without the owner's explicit OK.
- Small pull requests, one topic each. Describe what, why, how tested, what not tested.
- A change to behaviour, settings, ports or the API needs, in the same PR: a test, README, `CHANGELOG.md` (`Unreleased`), the manual (English and German) and, for the API, `docs/api.md`.

## Never in the repository
- Passwords, tokens, keys, private certificates, even in tests or examples.
- Host names, IP addresses, node names, ticket numbers or person names of a real installation. Examples only with `example.com` and `192.0.2.0/24`.
- Audio files without a clear free licence. Tests generate their own signals.
- Code from GPL projects. Third-party code only with a fitting licence and an entry in `THIRD_PARTY_NOTICES.md`.

## UI design
- UI changes follow `docs/DESIGN.md` (tokens in the style of [audio/ui](https://www.audio-ui.dev), same as aPlay; ideas only, no copied code). Check light, dark and auto, and English and German.
- Tell the owner whenever a wish goes against the design.

## Do not invent values
Ports, labels, metric names, API paths, flow formats and defaults come from the specification or the owner. Mark unknown names `TODO_` and ask.

## Report to the owner after each step
What changed (PR link), which tests ran and the result, what was not tested and why, open questions.
