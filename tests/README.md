# Web application's local test architecture

The test harnesses are not production rule implementations. All direct engine tests run the actual embedded Rust/WASM; real browser suites open the application's actual HTML and browser adapter. Small Node VM tests verify narrower adapter and presentation contracts. Legacy remains a separate older application/test tree.

## Run without remote CI

Install the **active** browser dependency from its own lock, using available local npm cache:

    npm --prefix tests ci --offline --ignore-scripts --no-audit --no-fund

Legacy has its own dependencies in tests/legacy/package.json. The runner never installs packages or downloads browsers/toolchains. If needed, and already cached, install the separate legacy package locally:

    npm --prefix tests/legacy install --offline --ignore-scripts --no-package-lock --no-audit --no-fund

Ensure the locally available Chromium cache (or CHROMIUM executable path) and wasm-validate (WebAssembly Binary Toolkit) are present. Set WABT_BIN to the directory of an existing wasm-validate binary if it is not on PATH. Missing prerequisites fail rather than silently skip. The data group uses the current Cargo build.rs executable (via its exact compiler-artifact message) to run missing-file/duplicate-ID generator failures; it also checks the D2 asset closure. The separate release-data group checks the exact frozen publication baseline without turning it into a general growth restriction.

From the project root:

    python3 tools/validate-local.py all --list
    python3 tools/validate-local.py release-data   # exact frozen publication only
    python3 tools/validate-local.py wasm --log-dir /tmp/clinic-wasm-results
    python3 tools/validate-local.py browser
    python3 tools/validate-local.py all --keep-going --log-dir /tmp/clinic-all-results
    python3 tools/validate-local.py observations --log-dir /tmp/clinic-measurements

The all group checks syntax, data generation, native Rust, isolated generated-bundle verification, real shipped WASM, auxiliary contract tests, real Chromium and legacy. Active excludes legacy. Choose any group separately; tests can still be executed independently, for example:

    node tests/wasm/treatment-routes.cjs --expect-fixed
    node tests/wasm/ordinary-feedback-matrix.cjs /tmp/clinic-ordinary.json
    node tests/observations/characterization-baseline.cjs --json /tmp/clinic-fixed-trace.json
    node tests/observations/encyclopedia-perf.cjs --json /tmp/clinic-encyclopedia-perf.json

Observation benchmarks report measured data, not universal performance assertions. The local build gate copies source and database into isolated directories, checks two independent release builds against the committed wrapper/raw Wasm and verifies debug build support. A bundle built by a different toolchain can differ even if gameplay agrees; the gate reports that difference instead of overwriting it.

## Directory ownership / add a test

- data/: structural/catalog, generator, project layout and published-asset checks.
- wasm/: direct real embedded Rust/WASM ABI, game rules, timing and coverage.
- auxiliary/: narrow Node VM/bridge/UI-model contracts and local runner regression.
- browser/: actual Chromium end-to-end and browser contract tests.
- observations/: optional characterization and performance measurements.
- legacy/: isolated historical application and its own test package; not included in active.
- support/: shared test adapters (not independent executable suites).


- support/wasm.cjs: load/compile shipped bundle, optional explicit seed or custom random-byte source, WASM ABI/response, process-local save and restore, write count and actual reply-byte evidence. Default storage and live Game are independent. Raw rejected actions use submit; act asserts successful response. `readDepartmentJson(id, file)` is the shared fixture reader; it resolves the registered `database/manifests/specialties.json` directory (e.g. `ent` → `departments/otorhinolaryngology`) and never assumes directory names equal IDs. Layout fault-injection tests intentionally use exact paths.
- support/browser-bridge.cjs: VM adapter using actual web/runtime/bootstrap.js and bundled WASM. Explicit Map only when testing shared storage. It is not a real-browser concurrency proof.
- support/browser.cjs: genuine Chromium launch, default independent offline browser context, explicit shared context only for relevant conflict scenarios, actual bridge sequence completion rather than arbitrary sleeps. Existing UI tests retain their own domain assertions and special initialisation.
- local-suites.json: explicit active WASM, auxiliary, browser, data and observation test files with arguments. Place each new CJS/Python test in its corresponding directory and register its relative path exactly once, for example `["wasm/new-regression.cjs", "--exact"]`. The runner recursively discovers tests, refuses missing or unclassified files, duplicate entries, and entries outside their declared group. Support modules are syntax-checked but not standalone tests; legacy and dependency/results directories are excluded from active discovery.

Do not derive a scoring oracle solely from production rule evaluation, reuse a process-global pseudo-random stream, copy real player files into fixtures, or silently share state between unrelated scenarios. Keep all existing API/DOM assertions when changing fixture construction.

The five current suite directories replace the former flat tests/ layout; old path names in dated audit reports and implementation plans describe their historical snapshots, not current execution commands.
