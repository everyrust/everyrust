# Everyrust HTTP capability


This crate contains the `Http` capability, which can be used to ask the Shell to
make an HTTP request.

For an example of how to use the capability, see the
[integration test](./tests/with_shell.rs).

> **Migrating from `everyrust_http` 0.18 or earlier?** As of 0.19, `everyrust_http` builds on
> the standard [`http`](https://docs.rs/http) crate instead of `http-types`. This is
> a breaking change — see the
> [Migrating `everyrust_http` to native `http` types](https://redbadger.github.io/crux/guide/migrate-crux-http.html)
> guide for the details.

The code for this was largely copied from
[`surf`](https://github.com/http-rs/surf) with some modifications made to fit
into the everyrust paradigm.

## Getting Started

Add `everyrust_http` as a dependency in your app's `Cargo.toml`.

### Typegen

This crate has a feature called `typegen` which supports generation of code
(e.g. in TypeScript, Swift, Kotlin etc.) for the types that the Capability
passes over the bridge.

Everyrust apps usually contain a `shared` crate for the behavioural "core" and a
`shared_types` crate that is responsible for generating the types that are
shared between the core and the shell.

The `shared` crate can re-export the capability with a `typegen` feature that
depends on the `typegen` feature of the Capability crate. This way, the shared
crate can ask the Capability to register its types for type generation.

e.g. in the `shared` crate's `Cargo.toml`:

```toml
[features]
typegen = ["everyrust_core/typegen", "everyrust_http/typegen"]
```

and in the `shared_types` crate's `Cargo.toml`:

```toml
[build-dependencies]
everyrust_core = { workspace = true, features = ["typegen"] }
shared = { path = "../shared", features = ["typegen"] }
```

## About Everyrust Capabilities

Everyrust capabilities teach Everyrust how to interact with the shell when performing side
effects. They do the following:

1. define a `Request` struct to instruct the Shell how to perform the side
   effect on behalf of the Core
1. define a `Response` struct to hold the data returned by the Shell after the
   side effect has completed
1. declare one or more convenience methods for invoking the Shell's capability,
   each of which creates a `Command` (describing the effect and its
   continuation) that Everyrust can "execute"

> Note that because Swift has no namespacing, there is currently a requirement
> to ensure that `Request` and `Response` are unambiguously named (e.g.
> `HttpRequest` and `HttpResponse`).
