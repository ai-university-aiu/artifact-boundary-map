<h1 align="center">Artifact Boundary Map</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache--2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/status-0.1.0%20built-green?style=for-the-badge" alt="status 0.1.0 built">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>A static checker that looks for raw features that bypass the frozen transform and for live batch statistics that leak into serving.</strong></p>

---

## What is Artifact Boundary Map?

> Artifact Boundary Map is a static checker that examines the handoff between training-time data preparation and the serving runtime, and reports raw features that bypass the frozen transform and live batch statistics that leak into serving. It checks only what the saved files show (see the limits in the Completion document).

A raw input that feeds the transform and also goes around it is reported. Under `allow_stateless_operations`, a path around the transform is permitted only when a stateless computation changes the value before it reaches the model.

## Status: version 0.1.0 is built

The Rust library and the command-line program are built, tested, and run on real fixtures.

`cargo test` passes with 95 tests in the default build and 115 tests with `--all-features`, `cargo build --release` succeeds in both, `cargo clippy --all-targets --all-features` reports 0 warnings, and the comment checker reports 0 violations.

The optional cloud storage adapters for `gs://`, `s3://`, and `abfss://` are now **built behind Cargo features**, and they have been tested against simulated stores and against free open source storage emulators on the same computer, never against a real cloud.

### Build and use

```
cargo build --release
cargo test
cd tests/conformance/cases/raw_bypass_missing_transform
../../../../target/release/artifact_boundary_map verify_boundary --contract contract.yaml --runtime_manifest manifest.yaml --as_of 2026-12-23T00:00:00Z
```

Commands: `verify_boundary`, `inspect`, `render`, `list_waivers`, `print_schema`, `initialize_contract`. Exit codes: 0 pass, 1 violation, 2 configuration error, 3 unreachable input, 4 internal error.

A YAML contract, manifest, waiver file, or declaration in which one mapping repeats a key is refused with exit code 2 and no output, and the message names the key and its line A JSON document, a render input, or a manifest annotation in which one object repeats a key is refused the same way, and a malformed JSON document keeps its original error.

### Cloud locations (optional, off by default)

The default build has no cloud code and no new dependency, and it refuses cloud locations with exit code 3, exactly as before.

Three Cargo features switch on the adapters, and each of them switches on the shared base feature `cloud_storage`, which holds the optional libraries and is not part of the default build, which use the open source `object_store` crate (Apache-2.0):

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

### Testing the cloud adapters against free open source emulators

The emulator tests run the real adapters over real web connections to storage look-alikes on your own computer, so they need no cloud account, no real credential, and cost nothing.

They are off unless you ask: without `EMULATOR_TESTS=1`, each test prints a line that starts with `SKIPPED` and passes, so a plain `cargo test` stays hermetic.

| Platform | Emulator (version tested) | Licence (read from its LICENSE file) | Where to get it | Address used |
|---|---|---|---|---|
| Amazon Web Services | moto 5.2.7 | Apache-2.0 | https://github.com/getmoto/moto (`pip install "moto[server]"`) | `http://127.0.0.1:5001` |
| Google Cloud Platform | fake-gcs-server 1.56.1 | two-clause BSD | https://github.com/fsouza/fake-gcs-server | `http://127.0.0.1:4443` |
| Google Cloud Platform (writes) | storage-testbench, commit 34353fb | Apache-2.0 | https://github.com/googleapis/storage-testbench | `http://127.0.0.1:9000` |
| Microsoft Azure | Azurite 3.38.0 | MIT | https://github.com/Azure/Azurite (`npm install azurite`) | `http://127.0.0.1:10000` |

```
moto_server -H 127.0.0.1 -p 5001
fake-gcs-server -scheme http -host 127.0.0.1 -port 4443 -backend memory -public-host 127.0.0.1:4443
azurite-blob --blobHost 127.0.0.1 --blobPort 10000 --silent
EMULATOR_TESTS=1 cargo test --all-features --test emulator_storage -- --nocapture
```

Each platform runs seven checks (the storage-testbench test adds two more, described below): write then read back byte for byte, existence, sorted listing, missing object (exit code 3), oversized object refused with no download, the headline command `verify_boundary` giving the same report as a local run, and the output flag with exit code behavior. The real program is started with only the standard environment variables of each platform (`AWS_ENDPOINT` with `AWS_ALLOW_HTTP`, `STORAGE_EMULATOR_HOST`, and `AZURE_STORAGE_USE_EMULATOR`).

**Safety note for `STORAGE_EMULATOR_HOST`:** this setting is for local test emulators only. When it is set, the Google adapter skips the real credential search, sends an empty credential and allows plain http to whatever address it names. Never set it in production, in a shared environment, or with real data, and point it only at a local address such as `127.0.0.1`. When it is absent or blank, nothing changes.

Limits of the emulators: fake-gcs-server 1.56.1 rejects the simple upload request that the library sends, so the Google write operation is tested on storage-testbench instead (next section); Azurite offers only the blob endpoint, not the dfs endpoint, so the hierarchical namespace of the real `abfss` service is not tested; moto accepts any keys, so real signature checks are not tested.

#### Testing the Google write path against storage-testbench

Google's own storage-testbench accepts the upload request that the Google adapter sends, so the test `google_cloud_testbench_checks` runs the seven checks plus two write checks against it: five objects written through the adapter are read back byte for byte through the adapter and through the emulator's JSON interface, and the real program, run on input the adapter itself wrote, writes `verify_boundary --output` results and an `initialize_contract` draft to a Google location, with the written bytes equal to the local file result, the create-only rule refusing a second write, and `--overwrite` replacing it.

To get and start the testbench (it needs Python 3 and git, and listens on this computer only):

```
git clone https://github.com/googleapis/storage-testbench
cd storage-testbench
python3 -m venv venv
venv/bin/pip install -r requirements.txt
PATH="$PWD/venv/bin:$PATH" venv/bin/python testbench_run.py 127.0.0.1 9000 10
```

The `PATH` setting matters because the run script looks for `gunicorn` by name. The test finds the testbench at `127.0.0.1:9000`; set `GOOGLE_TESTBENCH_HOST` to use another address (a local one). Run it with `EMULATOR_TESTS=1 cargo test --all-features --test emulator_storage google_cloud_testbench -- --nocapture`. If nothing answers at that address the test prints a line that starts with `SKIPPED` and passes.

Limits of the testbench: it answers the XML-style list with 404, omits the `ETag` and `Last-Modified` headers from XML-style answers, answers the XML-style delete with 405, and answers the resumable upload with 501. The test code therefore puts a small shim (`tests/emulator_support/google_shim.rs`) in front of it that adds the two headers and answers the list from the JSON list, deletes test objects through the JSON interface, and does not test large resumable writes. The upload request itself reaches the testbench unchanged, but the read and list checks on it test the adapter together with the shim. Real Google is still not tested.

To point the Google adapter at an emulator yourself, set `STORAGE_EMULATOR_HOST=127.0.0.1:4443` (the standard convention). It has no effect when it is absent or blank, and no secret is read or sent on that path.

### Compatibility matrix (honest)

| Platform | Adapter | Evidence | Real cloud tests |
|---|---|---|---|
| Local folder | built | tested on one Linux machine with the fixtures | not applicable |
| Google Cloud Platform | **BUILT** | simulated store, plus fake-gcs-server 1.56.1 (reads), plus storage-testbench (adapter write tested, with its limits and a test shim, see above) | **NOT RUN (untested)** |
| Amazon Web Services | **BUILT** | simulated store, loopback mock server, plus moto 5.2.7 | **NOT RUN (untested)** |
| Microsoft Azure | **BUILT** | simulated store, plus Azurite 3.38.0 (blob endpoint only) | **NOT RUN (untested)** |

### NOT BUILT

- The `serve` command and REST interface.
- Thin libraries for Python, Java, JavaScript or TypeScript, Go, and C Sharp, and the C compatible interface.
- Real-cloud tests: Google Cloud Platform, Amazon Web Services, and Microsoft Azure are all **untested** against the real services; the emulators are look-alikes.
- Tests of the Google write operation against the real service, of large Google writes that need the resumable upload (the testbench does not implement it), and of the Azure dfs endpoint (Azurite does not offer it).
- Relative locations with `..` inside a cloud document (refused on purpose), and Azure locations without an account.

### Changelog

- A training transform in ONNX form is now recognised inside an ONNX serving model whose steps carry no scope name (as skl2onnx writes them), so correct exports are no longer reported as raw bypass; it must be present in full, with the same constants. 3 tests added (84 default, 104 all features).
- ONNX reductions are judged correctly: axes held by a `Constant` node are read, a reduction with no axes or an empty list counts as including the batch axis (unless `noop_with_empty_axes` is set), and the elementwise `Max`, `Min`, and `Mean` are no longer treated as reductions. Graph digests are unchanged. Tests rose to 81 (default) and 101 (all features).
- JSON documents that repeat a key in one object are now refused (exit code 2, no output, the key and its line and column named) by a new `strict_json_checker` module that runs before every existing JSON reading, including the render input and the JSON text of the manifest annotation; malformed JSON keeps its original error, a key written with a unicode escape counts as the same key, one conformance case (`contract_repeated_key_json`) and 13 tests were added, and the tests rose from 60 to 73 (default) and from 80 to 93 (all features).
- YAML documents that repeat a key in one mapping are now refused (exit code 2, no output, the key and line named) by a new `strict_yaml_reader` module that every YAML reading goes through; the runtime manifest reader no longer skips a part of a multi-document file that was refused for this reason; the keys `1` and `"1"` count as the same key because the tool keeps keys as text; one conformance case (`contract_repeated_key`) and 10 tests were added, and the tests rose from 50 to 60 (default) and from 70 to 80 (all features).
- The shared base feature behind the three cloud features was renamed from `cloud_storage_core` to `cloud_storage`; the three platform feature names are unchanged, no behavior changed, and the test counts are unchanged (50 default, 70 with all features).

- Google write path tested against Google's storage-testbench (`google_cloud_testbench_checks`, 9 checks, off unless `EMULATOR_TESTS=1`, address from `GOOGLE_TESTBENCH_HOST`); no product defect found; test helpers split into `tests/emulator_support/google_shim.rs` and `tests/emulator_storage/google_write_checks.rs`. The version stamp stays 0.1.0.
- Emulator tests added (`tests/emulator_storage.rs`, off unless `EMULATOR_TESTS=1`); the Google adapter now honors `STORAGE_EMULATOR_HOST`; the quality gates now also read `tests/emulator_support`. The version stamp stays 0.1.0.
- Cloud storage adapters added behind the features `google_cloud`, `amazon_web_services`, and `microsoft_azure`; the storage interface gained `write_bytes`; a routing adapter lets one run mix local and cloud locations. The version stamp stays 0.1.0 so that the conformance outputs are unchanged.

## The documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v1.txt) | what the tool is, what it is not, and why it exists (the vision) |
| [Specification](docs/2_Specification_v10.txt) | the full product requirements |
| [Pseudocode](docs/3_Pseudocode_v5.txt) | every algorithm, written in English Readable Code |
| [Architecture](docs/4_Architecture_v5.txt) | the Rust design and the platform adapters |
| [Refinement](docs/5_Refinement_v16.txt) | the test plan, risks, and gate checklist |
| [Completion](docs/6_Completion_v16.txt) | the honest status report |
| [Demonstration](docs/7_Demonstration_v7.txt) | the plan for showing the tool to the world |
| [Announcing paper](paper/artifact_boundary_map_paper_v8.txt) | the scientific paper that announces version 0.1.0, with its measurements and limits |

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
