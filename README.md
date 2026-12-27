<div align="center">

<picture>
  <source media="(max-width: 600px)" srcset="https://raw.githubusercontent.com/0GMou/platform/main/docs/images/standard-small.svg">
  <img src="https://raw.githubusercontent.com/0GMou/platform/main/docs/images/standard.svg" alt="The standard for learning by doing. A complete course, with its theory, its labs and its exams, in text files" width="100%">
</picture>
<br><br>

Without programming, and for any application that wants to read it.

**[Author guide](author-kit/guide.md)** · [Validator](#validator) · [Format](docs/format.md) · [Reference](docs/reference.md) · [The application](https://github.com/0GMou/platform) · [Español](README.es.md)

</div>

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

It is used like this:

```sh
validator new my-certification --example   # create one with an example of everything
validator check my-certification           # check it
validator guide                            # show the complete guide
```

To check a repository on GitHub on every change, add this step to a workflow, after `actions/checkout`:

```yaml
- uses: 0GMou/standard@main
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

See the [contribution rules](https://github.com/0GMou/platform/blob/main/CONTRIBUTING.md) and the [security policy](https://github.com/0GMou/platform/blob/main/SECURITY.md), shared by the whole project. Contributors assign the rights over what they contribute, with [an agreement](https://github.com/0GMou/platform/blob/main/AGREEMENT.md) that is signed in the pull request itself.

## License

[Apache License 2.0](LICENSE).
