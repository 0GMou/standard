<div align="center">

<img src="https://raw.githubusercontent.com/0GMou/platform/main/brand/banner.svg" alt="" width="100%">

# The standard for certifications

A complete course, with its theory, its labs and its exams, described in text files.<br>
Without programming, and for any application that wants to read it.

[![CI](https://img.shields.io/github/actions/workflow/status/0GMou/standard/ci.yml?branch=main&style=flat-square&label=tests&labelColor=181818)](https://github.com/0GMou/standard/actions/workflows/ci.yml?query=branch%3Amain)
[![License](https://img.shields.io/github/license/0GMou/standard?style=flat-square&label=license&labelColor=181818&color=d1121c)](LICENSE)

**English** · [Español](README.es.md)

[Author guide](author-kit/guide.md) · [Validator](#validator) · [Format](docs/format.md) · [Reference](docs/reference.md) · [The application](https://github.com/0GMou/platform)

</div>

**Status:** version 1.0 of the format.

## This is how an exercise is written

You say what has to be achieved and how it is checked. The application creates the machine, chooses the data of each attempt and grades it.

```toml
title = "Create a user"
minutes = 5
statement = "Create the user `{{var.user}}`, with a home folder, and add it to the group `{{var.team}}`."
hints = ["`useradd` creates users.", "Its option `-m` creates the home folder, and `-G` adds groups."]

[[objectives]]
id = "exists"
title = "The user {{var.user}} exists"
checks = [{ kind = "user", name = "{{var.user}}" }]

[[objectives]]
id = "in-group"
title = "It belongs to the group {{var.team}}"
checks = [{ kind = "user", name = "{{var.user}}", groups = ["{{var.team}}"] }]
```

`user` and `team` are variables: you say which values can be chosen, and each lab gets its own. The [complete example](author-kit/example) also has theory, questions, a lab, a mock exam and a translation.

## What a certification can have

- **Theory and questions:** lessons with videos and files, and questions to choose, to order, to complete or about an image.
- **Labs:** virtual machines, containers, network devices or the learner's own account in a cloud, with their networks and minimum requirements.
- **Grading:** by how the lab ends up, also after restarting it, by the programs used, or by what the learner finds out and writes.
- **Mock exams:** with time, parts, a passing score, allowed material and no internet.
- **Translations:** one folder per language. What is missing is shown in the original language.

## Documentation

| To | Read |
| --- | --- |
| Create a certification, by hand or with an AI | [Author guide](author-kit/guide.md) |
| Understand what each thing means | [Format](docs/format.md) |
| Look up a key or an error | [Reference](docs/reference.md) |
| Make another application compatible | [Conformance tests](conformance/README.md) and [JSON Schemas](schemas) |

## Validator

It checks a certification without installing the application, and gives the file and line of each problem. Download the [latest version](https://github.com/0GMou/standard/releases/latest): the program is inside `validator-windows-x86-64.zip` or `validator-linux-x86-64.tar.gz`.

A single command can also build it, and makes it available in any terminal. It requires a recent version of [Rust](https://www.rust-lang.org/tools/install). Windows also needs the Visual Studio Build Tools, which the installer of Rust offers; Debian and Ubuntu, `sudo apt install build-essential`.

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
