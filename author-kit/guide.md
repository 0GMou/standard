# Author guide

[Español](guide.es.md)

How to create a certification: a complete course with theory, questions, practice and mock exams. You do not need to program. You write text files, and the validator says what is wrong and on which line.

## Start

1. Download `validator` from the [releases page](https://github.com/0GMou/standard/releases). Unpack it in the folder where you are going to work and open a terminal there. In the examples, write `.\validator` in PowerShell and `./validator` in Linux.
2. Create the certification. The name of the folder is its id, in lower case and with hyphens:

   ```sh
   validator new my-certification
   ```

3. Edit the files with any text editor.
4. Check it as often as you want:

   ```sh
   validator check my-certification
   ```

## Create it with an AI

Give the AI these three files and your request:

- this guide;
- the [format](../docs/format.md);
- the [reference](../docs/reference.md).

Then run `validator check` and give it the errors until there are none. The validator checks the form, not the content: **have someone who knows the subject review the answers, and try each exercise**.

Useful rules to add to your request:

> Follow only the format, the reference and the guide. Do not invent keys. Write original questions: never real exam questions, not even from memory. If you do not know a fact, a download address or a checksum, say so instead of inventing it. Give each file with its full path.

## Order of work

1. **Blocks**, in `certification.toml`: the topics.
2. **Theory**, in `lessons/`: a `.toml` with the block and title, and a `.md` with the text.
3. **Questions**, in `questions/`.
4. **Practice**: first the image, then the lab, the variables, the scenario and the exercises.
5. **Mock exams**, in `exams/`: they reuse the questions and exercises you already have.

Each part is optional. A certification with only questions is valid, and the application only shows what it has.

## A complete exercise

Five small files. The first four are written once and serve every exercise.

`images/linux.toml` says which system to use and where to download it:

```toml
title = "Example Linux"
os = "linux"
architecture = "x86-64"
initialization = "cloud-init"

[[sources]]
kind = "disk"
providers = ["hyper-v", "kvm"]
url = "https://example.com/linux-1.0.qcow2"
format = "qcow2"
checksum = "sha256:<64 characters published by whoever makes the system>"
size-mib = 300
```

`labs/one-server.toml` says which machines are needed:

```toml
title = "One server"

[[machines]]
id = "server"
image = "linux"
cpus = { minimum = 1, ideal = 2 }
memory-mib = { minimum = 512, ideal = 1024 }
disk-gib = 10
```

`variables/people.toml` says what changes each time:

```toml
[team]
type = "choice"
values = ["sales", "support", "design"]

[user]
type = "choice"
values = ["ana", "luis", "marta"]
```

`scenarios/office.toml` joins the lab and the variables:

```toml
title = "Office"
lab = "one-server"
variables = ["people"]
```

`exercises/create-user.toml` is the exercise:

```toml
block = "users"
title = "Create a user"
scenario = "office"
statement = "Create the user `{{var.user}}` and add it to the group `{{var.team}}`, which already exists."
hints = ["`useradd` creates users.", "Its option `-G` adds groups."]
solution = "Run `sudo useradd -m -G {{var.team}} {{var.user}}`."

# What must exist before starting.
[[prepare]]
run = "groupadd --force {{var.team}}"

# How the application solves it, when the learner skips it and another exercise needs it.
[[solve]]
run = "useradd -m -G {{var.team}} {{var.user}}"

[[objectives]]
id = "user-exists"
title = "The user {{var.user}} exists"
checks = [{ kind = "user", name = "{{var.user}}" }]

[[objectives]]
id = "in-group"
title = "It belongs to the group {{var.team}}"
checks = [{ kind = "user", name = "{{var.user}}", groups = ["{{var.team}}"] }]
```

## Advice

- **Check the result, not the method.** Use `procedure` only if the real exam requires a specific tool.
- **One objective, one idea.** The learner sees which ones failed.
- **Link the exercises** with `requires` when one starts where another ends. If one deletes what others need, declare it with `undoes`.
- **Say the minimum you have tested.** Below it, the application does not start the lab.
- **Do not count on the name of an extra disk.** It can be `sda` in one start and `sdb` in the next. Look for the one without partitions, or by its size, and mount it by its UUID.
- **Use downloads of one exact version**, never the address of the latest one. Its content changes and the checksum would stop matching.
- **Copy the checksum** that the maker of the system publishes. SHA-256 and SHA-512 are accepted.
- **Write where the exam data comes from**, in `sources`, with the date. If the pass mark is not published, use `official = false`.
- **Raise `version`** each time you publish, and `revision` in an item that now asks for something different.

## Translate it

Repeat the path of the file inside `translations/<language>/` and write only the texts. What is missing is shown in the original language. `validator check` says how many are left.

## Publish it

A catalog is a public repository with this form:

```
catalog.toml
index.json
certifications/
  my-certification/
```

Write `catalog.toml`:

```toml
standard = "0.2"
language = "en"
title = "My catalog"
description = "What it offers."
```

And generate the index each time something changes:

```sh
validator index .
```

Add a `.gitattributes` file with the line `* text=auto eol=lf`, so that the files are the same on every system and match the index.

Learners add the address of your repository in the application.

## What you cannot include

- Real exam questions, even rewritten from memory. Exam agreements usually forbid it.
- Systems or programs whose license forbids sharing them. Use a `learner` source, which tells the learner where to get it.
- Private passwords or keys. Everything in a certification is public.
