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

    node tests/treatment-routes.cjs --expect-fixed
    node tests/ordinary-feedback-matrix.cjs /tmp/clinic-ordinary.json
    node tests/characterization-baseline.cjs --json /tmp/clinic-fixed-trace.json
    node tests/encyclopedia-perf.cjs --json /tmp/clinic-encyclopedia-perf.json

Observation benchmarks report measured data, not universal performance assertions. The local build gate copies source and database into isolated directories, checks two independent release builds against the committed wrapper/raw Wasm and verifies debug build support. A bundle built by a different toolchain can differ even if gameplay agrees; the gate reports that difference instead of overwriting it.

## File ownership / add a test

- support/wasm.cjs: load/compile shipped bundle, optional explicit seed or custom random-byte source, WASM ABI/response, process-local save and restore, write count and actual reply-byte evidence. Default storage and live Game are independent. Raw rejected actions use submit; act asserts successful response.
- support/browser-bridge.cjs: VM adapter using actual web/runtime/bootstrap.js and bundled WASM. Explicit Map only when testing shared storage. It is not a real-browser concurrency proof.
- support/browser.cjs: genuine Chromium launch, default independent offline browser context, explicit shared context only for relevant conflict scenarios, actual bridge sequence completion rather than arbitrary sleeps. Existing UI tests retain their own domain assertions and special initialisation.
- local-suites.json: explicit active WASM, auxiliary, browser, data and observation test files with arguments. Add each new root CJS/Python test to exactly one group when changing it. The runner refuses unclassified tests, missing files and duplicate classifications. Support modules are syntax-checked, not treated as standalone tests. Legacy stays separate.

Do not derive a scoring oracle solely from production rule evaluation, reuse a process-global pseudo-random stream, copy real player files into fixtures, or silently share state between unrelated scenarios. Keep all existing API/DOM assertions when changing fixture construction.
