# Author guide

[Español](guide.es.md)

How to create a certification: a complete course with theory, questions, practice and mock exams. You do not need to program. You write text files, and the validator says what is wrong and on which line.

## Start

1. Install the [validator](../README.md#validator), with a single command. Then open a terminal in the folder where you are going to work.
2. Create a catalog, which is the folder of your certifications, and a certification inside. The name of its folder is its id, in lower case and with hyphens:

   ```sh
   validator catalog my-catalog
   cd my-catalog
   validator new certifications/my-certification --example
   ```

   `--example` creates it with a small example of everything: theory, questions, two exercises with their lab, a mock exam and a translation. Without that option it is almost empty.

3. Change the texts of `catalog.toml` and the files of the certification, with any text editor. If you do not want the translation, delete `translations/`.
4. Check it all as often as you want, and correct what it says:

   ```sh
   validator check .
   ```

## Try it in the application

1. Write the index, which is what the application reads:

   ```sh
   validator index .
   ```

2. In **Catalog**, choose **Link a catalog** and write the path of the folder `my-catalog`.
3. Install the certification and do each exercise as a learner. Grade it before solving it, to see that it fails, and again afterwards.

When you change something, raise `version` in `certification.toml`, write the index again and choose **Check for news** in **Catalog**.

## Create it with an AI

This command puts the guide, the format, the reference and the complete example in a single file:

```sh
validator guide > complete-guide.md
```

Give it to the AI with your request and these rules:

> Follow only this document. Do not invent keys. Write original questions: never real exam questions, not even from memory. If you do not know a fact, a download address or a checksum, say so instead of inventing it. Give each file with its full path.

Then run `validator check` and give it the errors until there are none. The validator checks the form, not the content: **have someone who knows the subject review the answers, and try each exercise**.

## Order of work

1. **Blocks**, in `certification.toml`: the topics.
2. **Theory**, in `lessons/`: a `.toml` with the block and title, and a `.md` with the text.
3. **Questions**, in `questions/`.
4. **Practice**: first the image, then the lab, the variables, the scenario and the exercises.
5. **Mock exams**, in `exams/`: they reuse the questions and exercises you already have.

Each part is optional. A certification with only questions is valid, and the application only shows what it has.

## How the parts of an exercise fit

The [example](example) has them all. The first four are written once and serve every exercise:

| File | What it says |
| --- | --- |
| [`images/debian.toml`](example/images/debian.toml) | Which system to use, where to download it and in which environments it works |
| [`labs/server.toml`](example/labs/server.toml) | Which machines and networks are needed |
| [`variables/people.toml`](example/variables/people.toml) | What changes each time |
| [`scenarios/office.toml`](example/scenarios/office.toml) | Joins the lab and the variables, and prepares the starting point |
| [`exercises/create-user.toml`](example/exercises/create-user.toml) | The statement, the hints, the solution and the objectives that are checked |

In an exercise, `prepare` is what must exist before starting, and `solve` is how the application does it if the learner skips it and another exercise needs it. Each objective has its checks, and those that are repeated go in `checks/`, as [`private-folder.toml`](example/checks/private-folder.toml).

## Systems that the learner provides

When a system cannot be shared, the learner downloads it with their account and chooses the file in the application. The image has a `learner` source:

```toml
[[sources]]
kind = "learner"
id = "official-disk"
providers = ["hyper-v", "kvm", "proxmox"]
url = "https://vendor.example/downloads"
format = "qcow2"
instructions = "Sign in with your account and download the disk for virtual machines, not the installer."
admitted = [
  { name = "system-10.1-x86_64-kvm.qcow2", checksum = "sha256:…" },
]
```

- **Ask for the disk, not for the ISO.** An ISO is the installer: it does not start a lab. The disk (`.qcow2`, `.vhdx`, `.vhd` or `.raw`) already has the system installed. Manufacturers usually publish it for virtual machines or for the cloud, with cloud-init.
- **`admitted` is optional.** With that list, the application calculates the SHA-256 of the file and only admits those that are in it. Add a line for each file that you have tried, and another one when the manufacturer publishes a new one. Without the list, any disk is admitted.
- **Copy the checksum from the official page**, and make sure that it is the one of the disk and not the one of the ISO.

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

1. Run `validator index .` each time something changes.
2. Upload the catalog to a public repository, for example on GitHub, with all its files, also `.gitattributes`: it makes them the same on every system, so that they match the index.
3. Learners link the address of your repository in **Catalog**.

## What you cannot include

- Real exam questions, even rewritten from memory. Exam agreements usually forbid it.
- Systems or programs whose license forbids sharing them. Use a `learner` source, as [Systems that the learner provides](#systems-that-the-learner-provides) explains.
- Private passwords or keys. Everything in a certification is public.
