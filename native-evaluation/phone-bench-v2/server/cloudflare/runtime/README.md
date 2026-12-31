# Worker runtime smoke (local only)

Runs the production modules without rewriting application code, using Cloudflare's official Miniflare 5.20261217.1 and its pinned workerd 1.20261217.1. D1 and R2 are **local Cloudflare emulations**, not remote bindings. This is separate from the faster Node/SQLite unit suite.

From this directory (intended location: `server/cloudflare/runtime/`, next to `src/` under `cloudflare/`):

```sh
npm ci --ignore-scripts --no-audit --no-fund
node runtime-smoke.mjs ..
```

If the harness is elsewhere, pass the absolute path to the tested `server/cloudflare` directory. Its parent must contain `test_receiver.py` and `receiver.py`. Node 24 and Python 3 were used. Initial npm install retrieves public dependencies; a prefilled npm cache also supports `npm ci --offline --ignore-scripts --no-audit --no-fund`. No Cloudflare CLI, login, account, API token, signing material or phone is needed. Dependencies are tooling only, not bundled in the Worker or APK.

The test applies the checked-in D1 migration, uses a generated synthetic report and ephemeral local tokens, binds only loopback and runs Worker requests against a reserved `.invalid` HTTPS origin via Miniflare. It disables the Worker’s outbound fetch, and does not bind the release bucket in the default configuration. It reruns workerd against the same **temporary** state to check persistence; temporary D1/R2 state is removed afterwards.

See `workerd-results.txt` for the observed scenario results. These include concurrent authenticated uploads with the same and different UUIDs, retention triggered through the scheduled-event handler, monotonic hot config, cold-update manifest suppression when the exact release object is missing, malformed or deleted, and byte-level retrieval of a small synthetic R2 object with pinned identity/length. Default and explicitly disabled manifests are also tested with no R2 binding. Exact HEAD call counts and simulated HEAD errors are tested by the separate Node unit suite. The object is **not** an Android package. This does not verify production DNS/TLS, account limits, real D1/R2 permissions, scheduled delivery, network latency, package signature, or a handset update.
