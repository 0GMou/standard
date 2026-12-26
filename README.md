# Standard

[Español](README.es.md)

The open format for describing a certification (a complete course) with text files, without code. The [application](https://github.com/0GMou/platform) reads it, and any other application can adopt it.

**Status:** version 0.3 of the format, which version 1.0 of the validator reads. It also reads what is written for 0.2.

| To | Read |
| --- | --- |
| Create a certification, by hand or with an AI | [Author guide](author-kit/guide.md) |
| Understand what each thing means | [Format](docs/format.md) |
| Look up a key or an error | [Reference](docs/reference.md) |
| Make another application compatible | [Conformance tests](conformance/README.md) and [JSON Schemas](schemas) |

## Validator

It checks a certification without installing the application, and gives the file and line of each problem. Download the [latest version](https://github.com/0GMou/standard/releases/latest): the program is inside `validator-windows-x86-64.zip` or `validator-linux-x86-64.tar.gz`.

A single command can also build it, and makes it available in any terminal. It requires [Rust](https://www.rust-lang.org/tools/install) 1.88 or later. Windows also needs the Visual Studio Build Tools, which the installer of Rust offers; Debian and Ubuntu, `sudo apt install build-essential`.

```sh
cargo install --locked --git https://github.com/0GMou/standard
```

To update it, repeat the command. It is used like this:

```sh
validator new my-certification --example   # create one with an example of everything
validator check my-certification           # check it
validator guide                            # show the complete guide
```

To check a repository on GitHub on every change, add this step to a workflow, after `actions/checkout`:

```yaml
- uses: 0GMou/standard@v1.0.0
```

## Development

The structure of the files is only in `schemas/`. The validator, the default values, the translations and the reference come from there. `src/` has the rules that a schema cannot express, and `crates/schema/` a library, which knows nothing of certifications, that checks a value against a schema.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run -- reference > docs/reference.md   # after changing a schema or a message
```

A new rule needs a case in [conformance/invalid](conformance/README.md#adding-a-case).

## Contributing and security

See the [contribution rules](https://github.com/0GMou/platform/blob/main/CONTRIBUTING.md) and the [security policy](https://github.com/0GMou/platform/blob/main/SECURITY.md), shared by the four repositories of the project.

## License

[Apache License 2.0](LICENSE).
