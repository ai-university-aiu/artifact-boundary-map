<h1 align="center">Artifact Boundary Map</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache--2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/status-0.1.0%20built-green?style=for-the-badge" alt="status 0.1.0 built">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>A static checker that proves raw features never bypass the frozen transform and that live batch statistics never leak into serving.</strong></p>

---

## What is Artifact Boundary Map?

> Artifact Boundary Map is a static checker that examines the handoff between training-time data preparation and the serving runtime, and proves that raw features never bypass the frozen transform and that live batch statistics never leak into serving.

## Status: version 0.1.0 is built

The Rust library and the command-line program are built, tested, and run on real fixtures.

`cargo test` passes with 50 tests in the default build and 64 tests with `--all-features`, `cargo build --release` succeeds in both, `cargo clippy --all-targets --all-features` reports 0 warnings, and the comment checker reports 0 violations.

The optional cloud storage adapters for `gs://`, `s3://`, and `abfss://` are now **built behind Cargo features**, and they have been tested only against simulated stores, never against a real cloud.

### Build and use

```
cargo build --release
cargo test
cd tests/conformance/cases/raw_bypass_missing_transform
../../../../target/release/artifact_boundary_map verify_boundary --contract contract.yaml --runtime_manifest manifest.yaml --as_of 2026-12-23T00:00:00Z
```

Commands: `verify_boundary`, `inspect`, `render`, `list_waivers`, `print_schema`, `initialize_contract`. Exit codes: 0 pass, 1 violation, 2 configuration error, 3 unreachable input, 4 internal error.

### Cloud locations (optional, off by default)

The default build has no cloud code and no new dependency, and it refuses cloud locations with exit code 3, exactly as before.

Three Cargo features switch on the adapters, which use the open source `object_store` crate (Apache-2.0):

| Feature | Location form | Credentials come from the standard places of the platform |
|---|---|---|
| `google_cloud` | `gs://bucket/path` | environment variables, credential files, attached service identity |
| `amazon_web_services` | `s3://bucket/path` | environment variables, credential files, attached service identity |
| `microsoft_azure` | `abfss://container@account.dfs.core.windows.net/path` | environment variables, credential files, attached service identity |

```
cargo build --release --features amazon_web_services
cargo build --release --all-features
artifact_boundary_map verify_boundary --contract s3://my-bucket/case/contract.yaml --runtime_manifest s3://my-bucket/case/manifest.yaml --saved_model s3://my-bucket/exports/model --as_of 2026-12-23T00:00:00Z
```

Rules for cloud locations:

- The tool never reads a credential itself, and no secret is written to a log, report, or error.
- A location with a dotted segment (`..` or `.`), an empty segment, or a malformed container is refused with exit code 3.
- The form `abfss://container/path` without an account is refused on purpose.
- A missing object, denied access, missing credentials, or an unreachable store gives exit code 3 and names the location.
- The size limit is applied after a size request and before any download, and large objects are read in 8 megabyte chunks.
- `--output` can also write to a cloud location.

### Compatibility matrix (honest)

| Platform | Adapter | Evidence | Real cloud tests |
|---|---|---|---|
| Local folder | built | tested on one Linux machine with the fixtures | not applicable |
| Google Cloud Platform | **BUILT** | translation tested against a simulated store only | **NOT RUN (untested)** |
| Amazon Web Services | **BUILT** | translation tested against a simulated store and a loopback mock server only | **NOT RUN (untested)** |
| Microsoft Azure | **BUILT** | translation tested against a simulated store only | **NOT RUN (untested)** |

### NOT BUILT

- The `serve` command and REST interface.
- Thin libraries for Python, Java, JavaScript or TypeScript, Go, and C Sharp, and the C compatible interface.
- Real-cloud tests: Google Cloud Platform, Amazon Web Services, and Microsoft Azure are all **untested** against the real services.
- Relative locations with `..` inside a cloud document (refused on purpose), and Azure locations without an account.

### Changelog

- Cloud storage adapters added behind the features `google_cloud`, `amazon_web_services`, and `microsoft_azure`; the storage interface gained `write_bytes`; a routing adapter lets one run mix local and cloud locations. The version stamp stays 0.1.0 so that the conformance outputs are unchanged.

## The documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v1.txt) | what the tool is, what it is not, and why it exists (the vision) |
| [Specification](docs/2_Specification_v1.txt) | the full product requirements |
| [Pseudocode](docs/3_Pseudocode_v2.txt) | every algorithm, written in English Readable Code |
| [Architecture](docs/4_Architecture_v1.txt) | the Rust design and the platform adapters |
| [Refinement](docs/5_Refinement_v4.txt) | the test plan, risks, and gate checklist |
| [Completion](docs/6_Completion_v4.txt) | the honest status report |
| [Demonstration](docs/7_Demonstration_v3.txt) | the plan for showing the tool to the world |
| [Announcing paper](paper/artifact_boundary_map_paper_v3.txt) | the scientific paper that announces version 0.1.0, with its measurements and limits |

## How it is built

- **Portable.** Runs on open source software with no cloud account, and on Google Cloud Platform, Amazon Web Services, and Microsoft Azure, with the open source path first.
- **Reachable from any language.** One Rust core, a JSON command-line interface, JSON schemas, a REST interface, and thin official libraries for Python, Java, JavaScript or TypeScript, Go, and C Sharp.
- **Independent.** This tool stands alone, with no shared library between it and the other five tools of the family.
- **Readable.** Names are whole English words, and code carries English Readable Code comments with a Purpose clause on every function, block, and line.

## The rules this repository follows

Read [CONSTITUTION.md](CONSTITUTION.md) for the full text: The Portability Commandment, The Language Reach Commandment, The English Readable Code Commandment, The Documentation-First Commandment, The Names-Not-Numbers Commandment, The Scientific Paper Commandment, The Whole-Word Commandment, and the Ratified Decisions.

## License

Apache-2.0. See [LICENSE](LICENSE).

---

<p align="center">Part of the <strong>AIU</strong> (Artificial Intelligence University) family of open standards and tools.</p>
