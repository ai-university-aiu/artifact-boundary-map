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

`cargo test` passes with 44 tests, `cargo build --release` succeeds, and the comment checker reports 0 violations.

### Build and use

```
cargo build --release
cargo test
cd tests/conformance/cases/raw_bypass_missing_transform
../../../../target/release/artifact_boundary_map verify_boundary --contract contract.yaml --runtime_manifest manifest.yaml --as_of 2026-12-23T00:00:00Z
```

Commands: `verify_boundary`, `inspect`, `render`, `list_waivers`, `print_schema`, `initialize_contract`. Exit codes: 0 pass, 1 violation, 2 configuration error, 3 unreachable input, 4 internal error.

### NOT BUILT in 0.1.0

- Cloud storage adapters (`gs://`, `s3://`, `abfss://`): they return exit code 3 and say so.
- The `serve` command and REST interface.
- Thin libraries for Python, Java, JavaScript or TypeScript, Go, and C Sharp, and the C compatible interface.
- Platform tests: Google Cloud Platform, Amazon Web Services, and Microsoft Azure are all **untested**.

## The documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v1.txt) | what the tool is, what it is not, and why it exists (the vision) |
| [Specification](docs/2_Specification_v1.txt) | the full product requirements |
| [Pseudocode](docs/3_Pseudocode_v1.txt) | every algorithm, written in English Readable Code |
| [Architecture](docs/4_Architecture_v1.txt) | the Rust design and the platform adapters |
| [Refinement](docs/5_Refinement_v3.txt) | the test plan, risks, and gate checklist |
| [Completion](docs/6_Completion_v3.txt) | the honest status report |
| [Demonstration](docs/7_Demonstration_v2.txt) | the plan for showing the tool to the world |
| [Announcing paper](paper/artifact_boundary_map_paper_v2.txt) | the scientific paper that announces version 0.1.0, with its measurements and limits |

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
