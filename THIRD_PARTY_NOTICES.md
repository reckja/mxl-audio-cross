# Third-party notices

| Source | Licence | Used for |
| --- | --- | --- |
| audio/ui design skill (https://github.com/ouestlabs/audio-ui) | MIT (copyright 2025 Ouest Labs) | Colour values, token names and design rules of the «Modern» direction in `docs/DESIGN.md` and in the CSS of `web/index.html` and `web/manual.html`. Values and principles only, no source code |
| nmos_crosspoint (https://github.com/3dmedium/nmos_crosspoint) | MIT | Idea of a crosspoint grid for NMOS. No code used |
| anyhow 1 (https://github.com/dtolnay/anyhow) | MIT OR Apache-2.0 | Error handling in the backend |
| arc-swap 1 (https://github.com/vorner/arc-swap) | MIT OR Apache-2.0 | Atomic swap of the route table |
| axum 0.8 (https://github.com/tokio-rs/axum) | MIT | HTTP server and WebSocket |
| serde 1 (https://github.com/serde-rs/serde) | MIT OR Apache-2.0 | Serialisation of the state |
| serde_json 1 (https://github.com/serde-rs/json) | MIT OR Apache-2.0 | JSON |
| tokio 1 (https://github.com/tokio-rs/tokio) | MIT | Async runtime |
| tracing 0.1 (https://github.com/tokio-rs/tracing) | MIT | Logging |
| tracing-subscriber 0.3 (https://github.com/tokio-rs/tracing) | MIT | Log output and level filter |
| uuid 1 (https://github.com/uuid-rs/uuid) | Apache-2.0 OR MIT | UUIDv5 for stable NMOS IDs |
| tower 0.5, dev only (https://github.com/tower-rs/tower) | MIT | Tests of the HTTP router |
| http-body-util 0.1, dev only (https://github.com/hyperium/http-body) | MIT | Tests of the HTTP router |
| MXL / libmxl (https://github.com/dmf-mxl/mxl), commit 218ddaa0a08c12ffe75fc475ae65aa3d9eef16d7 | Apache-2.0 (`LICENSE.txt` of the repository) | Loaded at run time (`dlopen`); built by `scripts/build-mxl.sh`. No MXL code is copied |
| `mxl` and `mxl-sys` crates (`rust/` of the MXL repository, same commit) | Apache-2.0 (copyright Contributors to the Media eXchange Layer project) | Git dependencies: Rust bindings of libmxl (readers, timing, raw API of the writers). Transitive: libloading (ISC), thiserror (MIT OR Apache-2.0), bindgen and cmake (build time; BSD-3-Clause and MIT OR Apache-2.0) |
| libc 0.2 (https://github.com/rust-lang/libc) | MIT OR Apache-2.0 | `clock_gettime` (TAI check), `SCHED_FIFO` for the audio thread |
| vcpkg (https://github.com/microsoft/vcpkg) | MIT | Build time only, in `scripts/build-mxl.sh`; installs stduuid (MIT), spdlog (MIT), fmt (MIT), picojson (BSD-2-Clause) for libmxl. Not shipped in the image |

Licences of the crates were read from their `Cargo.toml` (versions in `Cargo.lock`). Transitive dependencies are not listed one by one; `TODO_` generate a full list with `cargo about` or `cargo deny` before a release.

### NMOS crates (placeholder)

`TODO_` Add the crates of `src/nmos/` here: name, licence, use.

The icons in `web/index.html` are drawn here as simple inline SVG paths.

Code from GPL projects must never be copied into this repository.

## NMOS module (added)

- reqwest 0.13 (MIT OR Apache-2.0), without TLS features. Transitive: hyper, hyper-util, http, http-body, tower-http, url, base64, bytes, futures-core (MIT and/or Apache-2.0); icu_* crates behind `url` (Unicode-3.0). `TODO_`: generate the full list with cargo about or cargo deny.
