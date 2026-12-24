# Standard

[Español](README.es.md)

The open format for describing a certification (a complete course) with text files, without code. The [application](https://github.com/0GMou/platform) reads it, and any other application can adopt it.

**Status:** version 0.2 of the format, the first one. Until 1.0, a new version may be incompatible with the previous one.

| To | Read |
| --- | --- |
| Create a certification, by hand or with an AI | [Author guide](author-kit/guide.md) |
| Understand what each thing means | [Format](docs/format.md) |
| Look up a key or an error | [Reference](docs/reference.md) |
| Make another application compatible | [Conformance tests](conformance/README.md) and [JSON Schemas](schemas) |

## Validator

It checks a certification without installing the application, and gives the file and line of each problem. Download it from the [releases page](https://github.com/0GMou/standard/releases).

```sh
validator new my-certification     # create one from the empty template
validator check my-certification   # check it
```

To check a repository on GitHub on every change, add this step to a workflow, after `actions/checkout`:

```yaml
- uses: 0GMou/standard@v0.2.0
```

## Development

The structure of the files is only in `schemas/`. The validator, the default values, the translations and the reference come from there. `src/` has the rules that a schema cannot express.

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo run -- reference > docs/reference.md   # after changing a schema or a message
```

A new rule needs a case in [conformance/invalid](conformance/README.md#adding-a-case).

## Contributing and security

See the [contribution rules](https://github.com/0GMou/platform/blob/main/CONTRIBUTING.md) and the [security policy](https://github.com/0GMou/platform/blob/main/SECURITY.md), shared by the four repositories of the project.

## License

[Apache License 2.0](LICENSE).
