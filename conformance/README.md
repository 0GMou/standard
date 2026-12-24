# Conformance tests

Certifications with their expected result, to check that a program reads the [standard](../docs/format.md) correctly. They are only data and do not depend on any application.

## Content

- `valid/<case>/certification/` is a valid certification. `expected.json` is its complete form, and `expected.<language>.json` is the same with the texts translated.
- `invalid/<case>.toml` describes a certification with a problem, as changes to a valid one.

To get every case as a complete folder:

```sh
validator export-conformance conformance <new folder>
```

Each folder in `invalid/` then has `certification/` and `expected.json`, a list of problems with `file`, `line` and `code`.

## What to check

1. Each valid certification is accepted, and its complete form is equal to the expected one. Compare them as JSON: the order of the keys does not matter, and `1` is equal to `1.0`.
2. Each invalid certification is rejected. Reporting the same `code` and `file` is recommended, and so is the line. Finding other problems caused by the same change is allowed.
3. The cases whose name starts with `warning-` are accepted. Reporting the warning is optional.

## The complete form

It is a single JSON object with everything an application needs:

- `certification` is `certification.toml`. Each kind of file has an object named after its folder, whose keys are the ids. `checks` is not included, because its content is already in the exercises.
- Missing keys with a default have it. Missing keys without one stay out.
- Each `use` is replaced by the checks it stands for, with their parameters filled in. A check of kind `script` keeps them in `parameters`, to give them to the script.
- Steps and checks have their `machine`.
- Labs have `providers`: the environments in which they can run, sorted.
- Lessons have their Markdown in `text`, and `reference` has that of its documents, by path.
- `modules` lists the needed parts of the application, sorted, and `standard` is the version.
- Dates are texts. Variables are not replaced.

## Adding a case

Write a file in `invalid/`:

```toml
description = "A lesson without title."
base = "complete" # a folder of valid/; this is the default

[[changes]]
file = "lessons/ports.toml"
find = "title = \"Ports\"\n" # must appear exactly once
replace = ""
# or `content = "…"` to write a whole file, or `delete = true`

[[expected]]
code = "missing-key"
file = "lessons/ports.toml"
line = 1 # this is the default
```

`cargo test` runs them all, and fails if a problem of the validator has no case.
