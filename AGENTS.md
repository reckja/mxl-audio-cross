# Rules for the coding agent

Derived from the aPlay `AGENTS.md`. `SPECIFICATION.md` is the reference for behaviour, `IMPLEMENTATION_PLAN.md` for steps and deviations, `docs/UI-WISHES.md` and `docs/api.md` for the UI and the API. If something is unclear or contradicts itself, ask the owner before writing code.

## Language and tools
- Code, comments, commit messages, README: English. Short, simple sentences. The manual is English and German.
- The WebUI is one HTML file without dependencies, CDN or build step.
- Backend: Rust, like aPlay and the MXL Audio Mixer. The MXL C API is bound by FFI at a pinned commit. IS-04 and IS-05 are written in Rust (no nmos-cpp). Before every merge: `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all`.
- No allocation, locks, logging, file or network access in the audio thread.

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
