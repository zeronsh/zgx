# CI's remote compile cache

A Cloudflare Worker (`zgx-ci-cache`, at
`https://zgx-ci-cache.<subdomain>.workers.dev`) serving sccache's
WebDAV backend over the R2 bucket `zgx-ci-cache`. ci.yml's Rust jobs put
sccache in front of rustc (`.github/actions/sccache`), so a crate compiled
once, on any runner of an OS, is fetched rather than compiled again.

What it serves (`worker.js`): GET and HEAD read an object, PROPFIND
(Depth 0) says whether one is there, MKCOL is a no-op (R2 has no
directories; every path ending in `/` is one), PUT writes. Everything else
is refused. Keys are kept under `sccache/` in the bucket, and a PUT may
write at most 100 MB (`MAX_BYTES`). The bucket's lifecycle rule deletes
objects 30 days after they were written: sccache never evicts.

Who may do what: a request carries `Authorization: Bearer <token>`.

| token | GitHub secret | where | may |
|---|---|---|---|
| read-only | `ZGX_CACHE_RO_TOKEN` (repository) | every job of a same-repository run | read |
| read-write | `ZGX_CACHE_RW_TOKEN` (environment `ci-cache-write`, deploys from `main` only) | main's push runs | read, write |

GitHub gives an environment's secrets only to a job allowed to deploy to
it, so a pull request that edits ci.yml to ask for the read-write token gets
nothing: pull requests read the cache, never write it. A fork's pull request
has no secret at all and builds without the cache. The Worker keeps only
each token's SHA-256 (the secrets `RO_TOKEN_SHA256` and `RW_TOKEN_SHA256`).

The endpoint reaches the workflow as the repository secret `ZGX_CACHE_URL`
(a secret, so the logs of this public repository mask it). Nothing in the
repository names it.

## Deploying

With a Cloudflare login that may edit Workers on the account that holds
the bucket (`bunx wrangler@4 login`; `CLOUDFLARE_ACCOUNT_ID` names it when
the login has several), from this directory:

    bunx wrangler@4 deploy

A new token pair: generate two random tokens, store them as the GitHub
secrets above, and their digests as the Worker's secrets, never the tokens:

    printf %s "$RO" | shasum -a 256 | cut -d' ' -f1 | tr -d '\n' | bunx wrangler@4 secret put RO_TOKEN_SHA256
    printf %s "$RW" | shasum -a 256 | cut -d' ' -f1 | tr -d '\n' | bunx wrangler@4 secret put RW_TOKEN_SHA256

## When it fails

sccache checks the cache when its server starts. Unreachable, or refusing
the token, it would fall back to a local disk cache: the action then leaves
rustc unwrapped and says so in a warning. A request failing mid-build is a
miss (a read) or a lost write, never a failed build. Workers Paid includes
10 million requests a month; each job's `sccache --show-stats` at its end
says how many it made (hits, misses and writes).
