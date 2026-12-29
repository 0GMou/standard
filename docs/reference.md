# Reference

<!-- Generated with `validator reference`. Change the schemas instead. -->

Keys of each file, and problems that the validator reports. The meaning of the format is in [format.md](format.md).

## `certification.toml`

Identity of the certification and its blocks.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `authors` | list |  | Who wrote it. |
| `blocks` | list | required | Thematic blocks, in order. Up to 1000 items. |
| `blocks[].description` | Markdown |  | What it covers. Translatable. |
| `blocks[].id` | string | required | Identifier used by lessons, questions and exercises. Up to 64 characters. |
| `blocks[].title` | text | required | Visible name. Up to 120 characters. Translatable. |
| `description` | text | required | Short description on the catalog card. Up to 200 characters. Translatable. |
| `id` | string | required | Permanent identifier, which is also the name of its folder in a catalog. Changing it creates a different certification. Windows keeps for itself some names, such as `con`. Up to 64 characters. |
| `image` | reference to asset | required | Image on the catalog card, inside assets/. |
| `language` | string | required | Language in which the certification is written, such as `en` or `pt-BR`. |
| `learner-data` | list |  | What the learner has to give to some lab, such as the key of a subscription. It has no spaces at its ends, and at most 1024 bytes. Up to 100 items. |
| `learner-data[].id` | string | required | Identifier used by the labs. Up to 64 characters. |
| `learner-data[].instructions` | Markdown | required | What it is for and how to get it. Translatable. |
| `learner-data[].pattern` | string |  | Regular expression that the whole value has to match. |
| `learner-data[].secret` | boolean | `true` | Whether it is hidden when it is written and in what the machines say. |
| `learner-data[].title` | text | required | Visible name. Up to 120 characters. Translatable. |
| `learner-data[].url` | string |  | Official page to get it. |
| `license` | string | required | SPDX expression of the license of the content, such as `CC-BY-SA-4.0`. |
| `report` | string |  | Page where whoever finds a mistake can tell it. |
| `sources` | list |  | Where the facts come from. |
| `sources[].checked` | string | required | Date on which it was last read. |
| `sources[].title` | string | required | Name of the source. |
| `sources[].url` | string | required | Address of the source. |
| `standard` | string | required | Version of the standard it is written for. |
| `syllabus` | list |  | What the learner has to know or do, such as the official objectives of an exam. Lessons, questions and exercises say with `covers` which ones they work on, the validator warns about those that nothing covers, and the learner sees how each one goes. Up to 10000 items. |
| `syllabus[].block` | reference to block | required | Block in which it is shown. |
| `syllabus[].id` | string | required | Identifier used by `covers`. Up to 64 characters. |
| `syllabus[].number` | string |  | How the original document calls it, such as `2.1`. Up to 20 characters. |
| `syllabus[].title` | text | required | Visible name. Up to 120 characters. Translatable. |
| `title` | text | required | Name on the catalog card. Up to 120 characters. Translatable. |
| `version` | string | required | Version of the certification, as three numbers of up to nine digits, such as `1.4.0`. Raise it on every published change. |

## `lessons/<id>.toml`

A theory lesson. Its text is in lessons/<id>.md.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `block` | reference to block | required | Block it belongs to, as declared in certification.toml. |
| `covers` | list |  | Points of the `syllabus` of certification.toml on which it works. Up to 1000 items. |
| `minutes` | integer |  | Estimated reading time. |
| `order` | integer | `0` | Position among the items of the same block. Ties are sorted by id. From -1000000 to 1000000. |
| `title` | text | required | Visible name. Up to 120 characters. Translatable. |

## `questions/<id>.toml`

A set of questions of one block.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `block` | reference to block | required | Block it belongs to, as declared in certification.toml. |
| `count` | integer |  | How many questions each attempt of practice has, picked at random. Without it, all of them. An exam does not look at it. |
| `covers` | list |  | Points of the `syllabus` of certification.toml on which it works. Up to 1000 items. |
| `introduction` | Markdown |  | Text shown with every question of the set, such as a case study. Translatable. |
| `order` | integer | `0` | Position among the items of the same block. Ties are sorted by id. From -1000000 to 1000000. |
| `questions` | list | required | The questions. |
| `title` | text | required | Visible name. Up to 120 characters. Translatable. |
| `together` | boolean | `false` | Whether an exam takes the whole set or nothing of it, in its order, as a case with several questions. It counts as one item. |
| `variables` | list |  | Groups of variables it uses, by file name in variables/. Up to 100 items. |

### Question

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `accepted` | list of text |  | Accepted answers of `text`. See how they are compared in the scoring rules. Up to 100 items. Translatable. |
| `answer` | string |  | Id of the right option of `single`. Up to 64 characters. |
| `answers` | list |  | Ids of the right options of `multiple`, or of the right areas of `hotspot`. Up to 100 items. |
| `areas` | list |  | Areas of the image of `hotspot`, which the learner sees marked. They are measured from the top left corner, as a percentage of the image. Up to 100 items. |
| `areas[].height` | number | required | Height. Up to 100. |
| `areas[].id` | string | required | Identifier, unique in the question. Up to 64 characters. |
| `areas[].title` | text | required | What there is in it, for those who do not see the image. It should not give the answer away. Up to 120 characters. Translatable. |
| `areas[].width` | number | required | Width. Up to 100. |
| `areas[].x` | number | required | Left side. From 0 to 100. |
| `areas[].y` | number | required | Top side. From 0 to 100. |
| `case-sensitive` | boolean |  | Whether `text` and `gaps` distinguish upper and lower case. |
| `covers` | list |  | Points of the `syllabus` on which it works, apart from those of its set. Up to 1000 items. |
| `decoys` | list of Markdown |  | Extra wrong choices for the right side of `match`. Up to 100 items. Translatable. |
| `explanation` | Markdown |  | Why the answer is right. Translatable. |
| `gaps` | list |  | The gaps of `gaps`. Up to 100 items. |
| `gaps[].accepted` | list of text | required | Right answers, compared as those of `text`. Up to 100 items. Translatable. |
| `gaps[].decoys` | list of text |  | Wrong choices. With them the gap is not written: it is chosen from a list with these and the accepted ones. Up to 100 items. Translatable. |
| `gaps[].id` | string | required | Identifier, unique in the question. Up to 64 characters. |
| `grading` | `all-or-nothing`, `partial` | `all-or-nothing` | `partial` gives part of the points for a partly right answer. See the scoring rules. |
| `id` | string | required | Identifier, unique in the set. Up to 64 characters. |
| `image` | reference to asset |  | Image of `hotspot`, inside assets/. |
| `kind` | `single`, `multiple`, `order`, `match`, `text`, `number`, `gaps`, `hotspot` | required | `single`: one right option. `multiple`: several. `order`: sort the options, which are written in the right order. `match`: join pairs. `text`: write a short answer. `number`: write a number. `gaps`: complete a text, a command or a file. `hotspot`: point at areas of an image. |
| `options` | list |  | Options of `single`, `multiple` and `order`, which needs at least 3. Up to 100 items. |
| `options[].credit` | number |  | Part of the points that a wrong option of `single` gives, when it is not the best one but is not bad either. |
| `options[].explanation` | Markdown |  | Why this option is right or wrong. Not in `order`. Translatable. |
| `options[].id` | string | required | Identifier, unique in the question. Up to 64 characters. |
| `options[].text` | Markdown | required | Visible text. Translatable. |
| `pairs` | list |  | Right pairs of `match`. Up to 100 items. |
| `pairs[].id` | string | required | Identifier, unique in the question. Up to 64 characters. |
| `pairs[].left` | Markdown | required | Fixed side. Translatable. |
| `pairs[].right` | Markdown | required | Side to choose. Translatable. |
| `penalty` | number | `0` | Part of its points that a wrong answer takes away: with 0.25, four wrong answers take away a right one. A blank answer is never penalized. An exam can have its own. From 0 to 1. |
| `points` | number | `1` | Points for a right answer. Up to 1000000. |
| `revision` | integer | `1` | Raise it when the item asks for something different, so that learners who passed it are told to review it. Do not raise it for typos. From 1 to 1000000. |
| `scored` | boolean | `true` | `false` shows the question in an exam without counting it and without telling the learner. |
| `shuffle` | boolean |  | Whether `single` and `multiple` may show the options in another order. |
| `text` | Markdown | required | The question. In `gaps` it has `{{gap.id}}` where each gap goes, also inside code. Translatable. |
| `tolerance` | number |  | How far from `value` a `number` can be and still be right. |
| `unit` | text |  | What a `number` measures, shown next to it. Up to 40 characters. Translatable. |
| `value` | number or string |  | Right answer of `number`. It can be a variable, such as `"{{var.hosts}}"`. |

## `exercises/<id>.toml`

A practical exercise.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `apply` | list |  | Steps that run what the learner has made, such as a playbook, before each check. If one fails, no objective is achieved. Up to 1000 items. |
| `block` | reference to block | required | Block it belongs to, as declared in certification.toml. |
| `clean` | list |  | Machines that are checked as this exercise gave them and not as the learner left them, to see what `apply` does by itself. The learner gets them back after the check, in a container and in a cloud without the programs that they had running. |
| `console` | list |  | Machines with Linux of which the learner only has the console during this exercise, to see and change how they start: a root password that nobody knows, or a system that does not start. After `prepare` they are turned off and on, and nobody waits for them. They are always restarted before checking, and one that does not answer then fails its objectives. |
| `covers` | list |  | Points of the `syllabus` of certification.toml on which it works. Up to 1000 items. |
| `credentials` | list |  | Users and passwords that this exercise makes the learner give to a network device. The application needs them to go on entering in its console. |
| `credentials[].machine` | string |  | Machine of the lab. May be omitted when the lab has only one. |
| `credentials[].password` | string | required | Its password, which the statement has to give. |
| `credentials[].user` | string |  | Omit it when only a password is asked for. |
| `deliverable` | table |  | Written work that the learner reviews with a checklist. It never changes the score. |
| `deliverable.checklist` | list of Markdown | required | Points that the learner reviews, of one line each. Translatable. |
| `deliverable.instructions` | Markdown | required | What it must contain. Translatable. |
| `deliverable.minutes` | integer |  | Time to write it, counted after the exercise or exam ends. From 1 to 10080. |
| `deliverable.title` | text | required | Name of the written work. Up to 120 characters. Translatable. |
| `gives` | list |  | States that it leaves for others, such as `["user"]`. Several exercises can give the same one, and then only one of them is done. Up to 100 items. |
| `grading` | `by-objective`, `all-or-nothing` | `by-objective` | `by-objective` gives the points of each objective achieved. `all-or-nothing` needs all of them. |
| `hints` | list of Markdown |  | Hints, shown one at a time. Translatable. |
| `level` | `easy`, `medium`, `hard` | `medium` | How hard it is among the others. An exam that picks at random looks for a similar total each time. |
| `minutes` | integer |  | Estimated time. From 1 to 10080. |
| `objectives` | list | required | What is graded. Up to 100 items. |
| `objectives[].accepted` | list of text |  | What the learner has to find out and write in the application, compared as the answers of a `text` question. With `checks` too, both are needed. Up to 100 items. Translatable. |
| `objectives[].advice` | Markdown |  | What to review when it is not achieved. It is shown with the reasons, so it can be about the solution. A file that is only linked from here is given with the result, and not during an exam. Translatable. |
| `objectives[].case-sensitive` | boolean |  | Whether `accepted` distinguishes upper and lower case. |
| `objectives[].checks` | list |  | Checks that must all pass. Up to 1000 items. |
| `objectives[].id` | string | required | Identifier, unique in the exercise. Up to 64 characters. |
| `objectives[].points` | number | `1` | Points when it is achieved. Up to 1000000. |
| `objectives[].title` | text | required | What the learner sees as achieved or failed. Up to 120 characters. Translatable. |
| `order` | integer | `0` | Position among the items of the same block. Ties are sorted by id. From -1000000 to 1000000. |
| `prepare` | list |  | Steps that create the starting point of this exercise. Up to 1000 items. |
| `reboot` | boolean | `false` | Restart the machines before checking, so that only what survives counts. |
| `requires` | list |  | States that must already be in place, by the name that they have in `gives`. The name of an exercise of the same scenario is also a state, which that exercise gives. If the learner skipped it, the application runs the `solve` steps of an exercise that gives it. Up to 100 items. |
| `revision` | integer | `1` | Raise it when the item asks for something different, so that learners who passed it are told to review it. Do not raise it for typos. From 1 to 1000000. |
| `scenario` | reference to scenario | required | File name in scenarios/, without extension. |
| `scored` | boolean | `true` | `false` shows it in an exam without counting it and without telling the learner. |
| `solution` | Markdown |  | Explained solution, shown after the hints. Translatable. |
| `solve` | list |  | Steps that solve it automatically. Mandatory when another exercise requires what it gives. Up to 1000 items. |
| `statement` | Markdown | required | What the learner must achieve. Translatable. |
| `title` | text | required | Visible name. It cannot contain variables. Up to 120 characters. Translatable. |
| `tool-limits` | list |  | Programs that are forbidden or limited to a number of machines. |
| `tool-limits[].max-machines` | integer | `0` | Machines on which it may be used. 0 forbids it. From 0 to 1000. |
| `tool-limits[].on-breach` | `fail`, `warn` | `fail` | `fail` gives no points for the exercise or exam that declares the limit. `warn` only tells the learner. |
| `tool-limits[].program` | string | required | Program name, without path or arguments. |
| `undoes` | list |  | States that it destroys. Nothing that requires them can come later. Up to 100 items. |
| `variables` | list |  | Groups of variables it uses, by file name in variables/. Up to 100 items. |

## `scenarios/<id>.toml`

A lab with its variables and starting point. Exercises of the same scenario share machines and values.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `draw` | table |  | How many exercises of each block a practice has, drawn at random from those of the scenario, such as `{ accounts = 3, files = 2 }`. Those of a block that is not here are never drawn. Without it, the learner chooses among all of them. |
| `introduction` | Markdown |  | Situation shown with every exercise of the scenario. Translatable. |
| `lab` | reference to lab | required | File name in labs/, without extension. |
| `prepare` | list |  | Steps after those of the lab and before any exercise. Up to 1000 items. |
| `title` | text | required | Visible name. Up to 120 characters. Translatable. |
| `variables` | list |  | Groups of variables it uses, by file name in variables/. Up to 100 items. |

## `variables/<id>.toml`

A group of variables. Each table is one variable, and its values are generated together.


### Variable `address`

An IP address inside a network of the same group, without prefix length.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `distinct-from` | list |  | Other variables of the group whose value must be different. Up to 100 items. |
| `kind` | `address` | required | Says which of them it is. |
| `maximum` | integer | required | Highest position inside the network, included. |
| `minimum` | integer | required | Lowest position inside the network. 1 is the first usable address. |
| `network` | string | required | Name of a `network` variable of the same group. Up to 64 characters. |

### Variable `choice`

One value from a list.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `distinct-from` | list |  | Other variables of the group whose value must be different. Up to 100 items. |
| `kind` | `choice` | required | Says which of them it is. |
| `values` | list | required | Possible values. Up to 1000 items. |

### Variable `integer`

A whole number, such as a port or a numeric id.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `distinct-from` | list |  | Other variables of the group whose value must be different. Up to 100 items. |
| `kind` | `integer` | required | Says which of them it is. |
| `maximum` | integer | required | Highest value, included. From -9007199254740991 to 9007199254740991. |
| `minimum` | integer | required | Lowest value, included. From -9007199254740991 to 9007199254740991. |

### Variable `lookup`

The value that goes with that of another variable, such as the port of each service.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `from` | string | required | Name of a `choice` variable of the same group. Up to 64 characters. |
| `kind` | `lookup` | required | Says which of them it is. |
| `values` | table | required | The value for each one of those of `from`. Up to 1000 items. |

### Variable `network`

A network inside a larger one, written as `10.20.30.0/24`.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `distinct-from` | list |  | Other variables of the group whose value must be different. Up to 100 items. |
| `kind` | `network` | required | Says which of them it is. |
| `pool` | string | required | Larger network from which it is taken, such as `10.0.0.0/8`. |
| `prefix` | integer | required | Prefix length of the generated network. From 1 to 128. |

### Variable `string`

Random characters.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `characters` | `lowercase`, `alphanumeric`, `hexadecimal`, `digits` | `lowercase` | `lowercase`: a-z. `alphanumeric`: a-z, A-Z and 0-9. `hexadecimal`: 0-9 and a-f. `digits`: 0-9. |
| `distinct-from` | list |  | Other variables of the group whose value must be different. Up to 100 items. |
| `kind` | `string` | required | Says which of them it is. |
| `length` | integer | required | Number of characters. From 1 to 128. |

### Variable `text`

Text composed from other variables of the same group.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `kind` | `text` | required | Says which of them it is. |
| `value` | string | required | Text with `{{var.name}}` where a value goes. |

## `labs/<id>.toml`

Machines and networks. A lab can serve many scenarios.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `cloud` | table |  | Isolated space in the learner's own cloud account. |
| `cloud.permissions` | list of text | required | What the lab needs to manage, shown to the learner before installing. Translatable. |
| `cloud.resources` | list | required | Types of resources that the exercises make, as the provider calls them. The application only lets the learner make these, and deletes them with the lab. |
| `cloud.service` | `aws` | required | Cloud provider. |
| `keep-prepared` | boolean | `false` | Keep the machines as `prepare` leaves them, so that the next labs begin from there. For a preparation that takes long. |
| `learner-data` | list |  | What the learner has to give before the lab is made. Each `run` and `script` of its steps, and of the steps of its scenarios and exercises, receives it as `LEARNER_ID`, except in a device, which has no environment variables. |
| `machines` | list |  | Machines of the lab. Up to 100 items. |
| `networks` | list |  | Private networks of the lab. Up to 100 items. |
| `networks[].cidr` | string |  | Address range, such as `10.20.30.0/24` or a `network` variable. Mandatory with `ip`. |
| `networks[].id` | string | required | Identifier used by the machines. Up to 15 characters. |
| `networks[].internet` | boolean |  | Whether its machines can reach the internet. Only with `ip`. |
| `networks[].kind` | `ip`, `link` | `ip` | `ip`: the application gives an address to each machine. `link`: only the cable, which joins two cards at most, and whoever uses the machines gives the addresses. |
| `prepare` | list |  | Steps that leave the lab ready for any scenario. Up to 1000 items. |
| `release` | list |  | Steps before the machines are deleted, to give back what they have outside, such as a registration. Up to 1000 items. |
| `title` | text | required | Visible name. Up to 120 characters. Translatable. |
| `variables` | list |  | Groups of variables it uses, by file name in variables/. Up to 100 items. |

### Machine

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `cpus` | table | required | Virtual processors. |
| `cpus.ideal` | integer | required | Amount to give when the computer has room for it. From 1 to 16777216. |
| `cpus.minimum` | integer | required | Below this amount the lab must not start. From 1 to 16777216. |
| `disk-gib` | integer | required | Largest size of the system disk. If the one of the image is larger, the machine has that one. From 1 to 65536. |
| `empty` | `true` |  | Without anything installed. It takes the place of `image`: its disk is empty, and it starts by its networks. The application cannot enter in it. |
| `extra-disks` | list |  | Additional empty disks. The name that the system gives to each one, such as `/dev/sdb`, can be another one after it restarts: tell them apart by their size. Up to 100 items. |
| `extra-disks[].size-gib` | integer | required | Size of the disk. From 1 to 65536. |
| `id` | string | required | Identifier and host name. It cannot be `localhost`, which is how every machine calls itself. Up to 15 characters. |
| `image` | reference to image |  | File name in images/, without extension. |
| `interfaces` | list |  | Connections to the networks of the lab. Up to 100 items. |
| `interfaces[].address` | string |  | Address that is always inside its network: a fixed one, an `address` variable of the same network, or a `choice` of fixed ones. Without it, the application assigns one. Not in a `link`. |
| `interfaces[].network` | string | required | Network of the lab. Up to 15 characters. |
| `learner-access` | boolean | `true` | `false` hides the way in, as with a machine that must be reached from another one. |
| `learner-admin` | boolean | `true` | Whether that user can act as administrator. |
| `learner-user` | string | `student` | User with which the learner logs in. |
| `memory-mib` | table | required | Memory. |
| `memory-mib.ideal` | integer | required | Amount to give when the computer has room for it. From 1 to 16777216. |
| `memory-mib.minimum` | integer | required | Below this amount the lab must not start. From 1 to 16777216. |
| `nested-virtualization` | boolean | `false` | Whether it runs virtual machines inside. |
| `pages` | list |  | Web pages that the machine serves, such as the one of a server that the learner configures. The application opens them in the browser of the learner, without giving them the network of the lab. Up to 100 items. |
| `pages[].id` | string | required | Identifier, unique in the machine. Up to 64 characters. |
| `pages[].path` | string | `/` | Where it starts. |
| `pages[].port` | integer or variable | required | Port in which the machine serves it. From 1 to 65535. |
| `pages[].scheme` | `http`, `https` | `http` | With `https`, the browser warns the learner if it does not know the certificate. |
| `pages[].title` | text | required | What the learner sees. Up to 120 characters. Translatable. |

## `images/<id>.toml`

A system image for the machines of the labs.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `architecture` | `x86-64`, `arm64` | required | Processor architecture. A source can have another one. |
| `cpu-level` | `x86-64-v1`, `x86-64-v2`, `x86-64-v3`, `x86-64-v4` |  | Lowest x86-64 processor level that can start it. |
| `credentials` | table |  | Public user and password that the image already has. Never write a private one. |
| `credentials.password` | string | required | Its password. |
| `credentials.user` | string | required | Administrator user. |
| `firmware` | `uefi`, `bios` | `uefi` | How its disk starts. `bios` is for the systems that do not have what UEFI needs, as some network devices and old systems. |
| `initialization` | `cloud-init`, `windows-unattend`, `none` | `none` | How the application prepares the first start. `none` needs `credentials`. |
| `license` | table |  | Conditions that the learner must meet. Omit it when there are none. |
| `license.expires-days` | integer |  | Days it works after the first start. Windows says it itself. From 1 to 36500. |
| `license.name` | string | required | Name of the license. |
| `license.notice` | Markdown | required | What the learner must know or do. Translatable. |
| `license.online-activation` | boolean | `false` | Whether it needs internet to activate. |
| `license.url` | string | required | Official conditions. |
| `os` | `linux`, `windows`, `other` | required | Family of the system. `other` covers network devices and anything else, and only admits `command` checks. |
| `shell` | table |  | How to talk with a system without `initialization` that is not Linux or Windows, such as a network device. Its commands are written in its console. |
| `shell.answers` | list |  | What it can ask before it waits for a command, such as whether to follow an assistant in its first start. |
| `shell.answers[].when` | string | required | Regular expression of the question, in its last line. |
| `shell.answers[].write` | string | required | What is answered. Empty is only the key Enter. |
| `shell.begin` | list |  | Commands before the others each time that the application enters, such as the one that gives all the permissions. |
| `shell.configuration` | string |  | Command that writes its whole configuration, as it would read it in its first start. A simulator needs it to go back to a previous state. |
| `shell.error` | string |  | Regular expression of what it writes when a command is wrong. Then its exit code is 1, and 0 otherwise. |
| `shell.notice` | string |  | Regular expression of the lines that look like `error` and only warn of something. |
| `shell.prompt` | string | required | Regular expression of what it writes when it waits for a command, in its last line. |
| `shell.save` | list |  | Commands that keep its configuration when it is turned off. |
| `shell.saved-configuration` | string |  | Command that writes the configuration with which it would start now, which is what the learner has saved. A simulator needs it to know in a mock exam what would be lost by turning it off. |
| `shell.start-seconds` | integer | `600` | Longest time that it takes to start. From 1 to 86400. |
| `sources` | list | required | Where to get it for each environment. Up to 100 items. |
| `title` | text | required | Visible name. Up to 120 characters. Translatable, when it is more than a name. |

### Source `cloud`

An image that a cloud provider already has.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `architecture` | `x86-64`, `arm64` |  | Processor architecture of this source, when it is not the one of the image. |
| `kind` | `cloud` | required | Says which of them it is. |
| `reference` | string | required | Name or identifier of the image in that provider. With `aws`, the account of its owner and its name, such as `123456789012/image-name`, which are the same in every region. With `oci`, the name of a platform image without its date, such as `Canonical-Ubuntu-24.04-aarch64`, because only the latest ones are offered. |
| `service` | `aws`, `oci` | required | Cloud provider: Amazon Web Services or Oracle Cloud. |

### Source `container`

A container image.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `architecture` | `x86-64`, `arm64` |  | Processor architecture of this source, when it is not the one of the image. |
| `kind` | `container` | required | Says which of them it is. |
| `reference` | string | required | Full reference with its digest, such as `registry.example/name@sha256:…`. |
| `size-mib` | integer | required | Size of the download. From 1 to 16777216. |

### Source `disk`

A disk that the application downloads.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `architecture` | `x86-64`, `arm64` |  | Processor architecture of this source, when it is not the one of the image. |
| `checksum` | string | required | Checksum of the download, as `sha256:` or `sha512:` and the hexadecimal value. |
| `format` | `qcow2`, `vhdx`, `vhd`, `raw`, `iso` | required | Disk format. `iso` is an installer, and not a disk with the system already installed. |
| `kind` | `disk` | required | Says which of them it is. |
| `packaging` | `none`, `xz`, `gzip`, `zip`, `tar-xz`, `tar-gzip` | `none` | How the download is packed. An archive contains a single disk. |
| `providers` | list | required | Environments in which this source works. The application converts the disk format when needed. |
| `size-mib` | integer | required | Size of the download. From 1 to 16777216. |
| `url` | string | required | Address of one exact build, never of the latest one. |

### Source `learner`

A disk, or an installer, that the learner gets and gives to the application, because it cannot be shared.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `admitted` | list |  | The only files that are admitted. Omit it to admit any. A new file of the manufacturer is not admitted until it is here. |
| `admitted[].checksum` | string | required | Checksum of the file, as `sha256:` and the hexadecimal value. |
| `admitted[].name` | string | required | Name of the file in the official page, which the learner sees. Up to 200 characters. |
| `architecture` | `x86-64`, `arm64` |  | Processor architecture of this source, when it is not the one of the image. |
| `format` | `qcow2`, `vhdx`, `vhd`, `raw`, `iso` | required | Disk format. `iso` is an installer, and not a disk with the system already installed. |
| `id` | string | required | Identifier, unique in the image. The translations need it. Up to 64 characters. |
| `installation` | table |  | How the application installs the system by itself. It only goes with `format = "iso"`. Has exactly one of `kickstart`, in a `linux` image with `cloud-init`, or `editions`, in a `windows` one with `windows-unattend`. |
| `installation.disk-gib` | integer | `20` | Size of the disk in which it is installed. A machine can have a larger one. From 1 to 2048. |
| `installation.editions` | list |  | Editions of Windows with which the exercises work, as the installer calls them, such as `Windows Server 2025 Standard (Desktop Experience)`. The first one that it has is installed, whether it is complete or an evaluation. They are written with letters without accents, digits, spaces and `( ) . , -`. It needs `disk-gib`. |
| `installation.kickstart` | reference to file |  | Answers for the installer of the systems of the Red Hat family, inside files/. |
| `installation.language` | string |  | Language of that installer. `en-US` when it is omitted. |
| `instructions` | Markdown | required | How to get it. Translatable. |
| `kind` | `learner` | required | Says which of them it is. |
| `providers` | list | required | Environments in which this source works. The application converts the disk format when needed. |
| `url` | string | required | Official page to get it from. |

### Source `simulator`

A device that the network simulator of the learner already has. Only for `os = "other"` with `shell`.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `architecture` | `x86-64`, `arm64` |  | Processor architecture of this source, when it is not the one of the image. |
| `kind` | `simulator` | required | Says which of them it is. |
| `node` | string | required | Kind of device, as the simulator calls it, such as `iol-xe`. |
| `service` | `cml` | required | Simulator: Cisco Modeling Labs. |

## `checks/<id>.toml`

Checks written once and reused with `use`.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `checks` | list | required | Checks that must all pass. They cannot reuse others. Up to 1000 items. |
| `parameters` | list |  | Names that whoever reuses it must fill in. Written as `{{param.name}}`. |

## `exams/<id>.toml`

A mock exam. Hints and solutions are never shown during it.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `allowed-material` | list |  | What may be consulted. Up to 100 items. |
| `deliverable` | table |  | Written work that the learner reviews with a checklist. It never changes the score. |
| `deliverable.checklist` | list of Markdown | required | Points that the learner reviews, of one line each. Translatable. |
| `deliverable.instructions` | Markdown | required | What it must contain. Translatable. |
| `deliverable.minutes` | integer |  | Time to write it, counted after the exercise or exam ends. From 1 to 10080. |
| `deliverable.title` | text | required | Name of the written work. Up to 120 characters. Translatable. |
| `duration-minutes` | integer | required | Time limit. From 1 to 10080. |
| `feedback` | `none`, `result`, `blocks`, `full` | `blocks` | What is shown at the end. `none`: only that it was handed in. `result`: score and whether it passes. `blocks`: also the score of each block. `full`: also each answer and objective. |
| `instructions` | Markdown |  | Text shown before it starts. Translatable. |
| `internet` | `allowed`, `lab-offline`, `computer-offline` | `allowed` | `allowed`: nothing is cut. `lab-offline`: cut only for the lab. `computer-offline`: cut for the whole computer, if the learner accepts. |
| `max-restores` | integer |  | Times that the learner may restore the lab. Without it, there is no limit. From 0 to 1000. |
| `navigation` | `free`, `by-section`, `forward-only` | `free` | `free` allows going back. `forward-only` does not. `by-section` allows it inside each section, but not to the previous ones. |
| `order` | integer | `0` | Position among the items of the same block. Ties are sorted by id. From -1000000 to 1000000. |
| `pass` | table | required | Pass mark. |
| `pass.maximum` | number | `100` | Highest score of the scale. With 0 and 100, the score is a percentage. From -1000000 to 1000000. |
| `pass.minimum` | number | `0` | Lowest score of the scale. From -1000000 to 1000000. |
| `pass.official` | boolean | required | Whether the pass mark is published by whoever sets the exam. `false` shows it as an estimate. |
| `pass.score` | number | required | Lowest score that passes. It is higher than `minimum`. |
| `pausable` | boolean | `false` | Whether the clock can be stopped. |
| `penalty` | number |  | Part of the points of each question that a wrong answer takes away, in place of what the questions say. With 0, none does. From 0 to 1. |
| `reboot` | boolean | `false` | Restart the machines before checking every exercise, even if the exercise does not ask for it. |
| `sections` | list | required | Parts of the exam, in order. Up to 100 items. |
| `sections[].allowed-material` | list |  | What may be consulted in this section, by its identifiers. Without it, all that of the exam. Up to 100 items. |
| `sections[].break-minutes` | integer |  | Longest rest after the section, with the clock stopped. It needs `navigation` to be `by-section` or `forward-only`. From 1 to 10080. |
| `sections[].count` | integer |  | How many questions and exercises to pick at random. Without it, all of them. |
| `sections[].draw` | table |  | How many exercises of each block to pick at random, such as `{ accounts = 2, files = 1 }`. Those of a block that is not here are never picked. It cannot go with `count`. |
| `sections[].duration-minutes` | integer |  | Time limit of the section, inside that of the exam. When it ends, the next section begins. It needs `navigation` to be `by-section` or `forward-only`. From 1 to 10080. |
| `sections[].exercises` | list |  | Exercises, by file name in exercises/. Up to 1000 items. |
| `sections[].id` | string | required | Identifier, unique in the exam. Up to 64 characters. |
| `sections[].minimum` | number |  | Lowest percentage of the points of the section. Below it the exam is not passed, whatever its score is. Up to 100. |
| `sections[].questions` | list |  | Sets of questions, by file name in questions/. Up to 1000 items. |
| `sections[].quotas` | table |  | How many questions to pick at random from some of the sets, such as `{ accounts = 5, storage = 3 }`. The other sets give all of theirs. If there is a `count`, it picks from what these leave. |
| `sections[].shuffle` | boolean | `true` | Whether to change their order. Dependencies between exercises are always respected. |
| `sections[].title` | text | required | Visible name. Up to 120 characters. Translatable. |
| `sections[].weight` | number |  | Share of the final score. Either every section has it or none does. Up to 1000000. |
| `shared-machines` | boolean | `false` | Whether the exercises of the same scenario happen in the same machines, as when the whole exam has a single environment. What is broken in one affects the others. |
| `sources` | list |  | Where the facts come from. |
| `sources[].checked` | string | required | Date on which it was last read. |
| `sources[].title` | string | required | Name of the source. |
| `sources[].url` | string | required | Address of the source. |
| `timer` | `floating`, `page` | `floating` | `floating` stays above every window. `page` is only on the page. |
| `title` | text | required | Visible name. Up to 120 characters. Translatable. |
| `tool-limits` | list |  | Programs that are forbidden or limited to a number of machines. |
| `tool-limits[].max-machines` | integer | `0` | Machines on which it may be used. 0 forbids it. From 0 to 1000. |
| `tool-limits[].on-breach` | `fail`, `warn` | `fail` | `fail` gives no points for the exercise or exam that declares the limit. `warn` only tells the learner. |
| `tool-limits[].program` | string | required | Program name, without path or arguments. |

### Allowed material

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `document` | reference to reference |  | Text of `document`, inside reference/. |
| `id` | string | required | Identifier, unique in the exam. Up to 64 characters. |
| `kind` | `system`, `document`, `website`, `own-notes` | required | `system`: the help inside the lab. `document`: a text included in the certification. `website`: a site. `own-notes`: the learner's notes. |
| `title` | text | required | Visible name. Up to 120 characters. Translatable. |
| `url` | string |  | Address of `website`. |

## `catalog.toml`

Identity of a repository that offers certifications. Each folder inside certifications/ is one of them.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `description` | string | required | What it offers. Up to 200 characters. |
| `language` | string | required | Language of the title and the description. |
| `standard` | string | required | Version of the standard. |
| `title` | text | required | Visible name. Up to 120 characters. Translatable. |

## `index.json`

What a catalog offers, for the applications to show it before downloading anything. It is generated with `validator index`, and is never written by hand. A later version can add keys, so an application ignores those that it does not know.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `certifications` | list | required | Its certifications, sorted by folder. |
| `description` | string | required | The one of catalog.toml. |
| `language` | string | required | The one of catalog.toml. |
| `standard` | string | required | The one of catalog.toml. Each certification has its own. |
| `title` | string | required | The one of catalog.toml. |

### Certification of the index

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `description` | string | required | Description on the card. |
| `files` | list | required | All its files, sorted by path. |
| `folder` | string | required | Where it is, from the folder of the index. |
| `id` | string | required | The one of its certification.toml, as the six that follow `folder`. Up to 64 characters. |
| `image` | string | required | Image on the card. It is one of `files`. |
| `images` | list | required | The systems that its labs use. |
| `labs` | list | required | What each lab asks for. |
| `language` | string | required | Language in which it is written. |
| `license` | string | required | License of the content. |
| `modules` | list | required | Parts of the application that it needs, sorted. |
| `standard` | string | required | Version of the standard for which it is written. An application looks at it before anything else. |
| `title` | string | required | Name on the card. |
| `translations` | table | required | The texts that are shown before installing, in each language to which it is translated. |
| `version` | string | required | Version of its content. |

### File of the index

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `path` | string | required | Its path, from the folder of the certification. |
| `sha256` | string | required | Its SHA-256, in hexadecimal and in lower case. |
| `size` | integer | required | Its bytes. |

### Image of the index

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `architecture` | string | required | Its processor architecture. |
| `cpu-level` | string |  | Lowest x86-64 processor level that can start it, if it says so. |
| `firmware` | string |  | How its disk starts. |
| `id` | string | required | Its id. Up to 64 characters. |
| `license` | table |  | The `license` of the image, if it has one. |
| `sources` | list | required | Where it comes from. Each one has its `kind` and, if they are in the image, its `architecture`, `providers`, `service`, `node` and `size-mib`. |
| `title` | string | required | Its name. |

### Lab of the index

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `cloud` | table |  | The `cloud` of the lab, if it has one, with its `permissions`. |
| `cpus` | integer | required | The highest minimum of its machines, which share the processors of the computer. |
| `disk-gib` | integer | required | The disks of all its machines together, also the extra ones. |
| `id` | string | required | Its id. Up to 64 characters. |
| `internet` | boolean | required | Whether any of its networks goes out to the internet. |
| `machines` | integer | required | How many it has. |
| `memory-mib` | table | required | The memory of all its machines together. |
| `memory-mib.ideal` | integer | required | What it uses when there is room. |
| `memory-mib.minimum` | integer | required | Below it the lab does not start. |
| `nested-virtualization` | boolean | required | Whether any machine makes others inside it. |
| `providers` | list | required | Environments that can run all its machines, sorted. |
| `title` | string | required | Its name. |

### Translated image of the index

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `notice` | string |  | The `notice` of its `license`, if it is translated. |
| `title` | string |  | Its name, if it is translated. |

### Translated lab of the index

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `permissions` | list |  | The `permissions` of its `cloud`, if they are translated. |
| `title` | string |  | Its name, if it is translated. |

### Translation of the index

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `description` | string | required | Translated description. |
| `images` | table | required | The images that have something translated, by their id. |
| `labs` | table | required | The labs that have something translated, by their id. |
| `title` | string | required | Translated name. |

## Steps and checks

### Step

One action inside a machine, or in the account of the learner. Has exactly one of `run`, `script`, `file` or `resource`.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `as-learner` | boolean | `false` | Run as the learner's user instead of as administrator. |
| `file` | reference to file |  | File to copy to the machine, inside files/. |
| `id` | string |  | Identifier of `resource`, to write `{{resource.id}}` in the `properties` and the `run` of other steps. Up to 64 characters. |
| `machine` | string |  | Machine of the lab. May be omitted when the lab has only one. |
| `mode` | string |  | Permissions of the copied file, in octal. Only for `linux` machines. |
| `name` | string |  | Name of `resource`, as the check `cloud-resource` looks for it. |
| `owner` | string |  | Owner of the copied file. Without it, it is the administrator, or the learner with `as-learner`. Only for `linux` machines. |
| `properties` | table |  | Properties of `resource`, as the provider calls them. |
| `resource` | string |  | Type of a resource to make in the account of the learner, as the provider calls it. It has to be in `cloud.resources` of the lab. |
| `restart` | boolean | `false` | Restart the machine when the step ends, and wait until it answers. Only what asks for it needs it, such as a new domain. |
| `run` | string |  | Command for the shell of the machine. |
| `script` | reference to script |  | Script to run, inside scripts/. |
| `substitute` | boolean |  | Replace the variables inside the copied file. |
| `timeout-seconds` | integer | `60` | Longest time that one run may take. From 1 to 3600. |
| `to` | string |  | Full destination path of `file`. |

### Reused check

Inserts the checks of a file in checks/.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `use` | reference to check |  | File name in checks/, without extension. |
| `with` | table |  | Value of each parameter of the reused check. |

### Check `cloud-resource`

A resource in the learner's cloud account. The application asks the provider; the certification never receives the keys.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `exists` | boolean | `true` | `false` checks that it is absent, so nothing else of it can be asked. |
| `kind` | `cloud-resource` | required | Says which of them it is. |
| `name` | string | required | Name of the resource. With `aws`, its identifier, its tag `Name` or a property whose name ends in `Name`. |
| `properties` | table |  | Properties that must have the given value, as the provider calls them. One inside another is written with a dot. |
| `resource` | string | required | Type of resource, as the provider calls it. With `aws`, the one of CloudFormation, such as `AWS::EC2::VPC`. |
| `retry-seconds` | integer | `0` | Keep repeating a failed check during this time before it counts as failed. From 0 to 3600. |

### Check `command`

The result of a command. The command must not change the machine.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `as-learner` | boolean | `false` | Run as the learner's user instead of as administrator. |
| `exit-code` | integer | `0` | Expected exit code. A program ended by a signal gives 128 plus its number, as in a shell. In Windows, a code is the same with and without its sign. From -2147483648 to 4294967295. |
| `kind` | `command` | required | Says which of them it is. |
| `machine` | string |  | Machine of the lab. May be omitted when the lab has only one. |
| `output-contains` | string |  | Text that must appear in the standard output. |
| `output-equals` | string |  | Exact standard output, ignoring space at both ends. |
| `output-matches` | string |  | Regular expression that must match somewhere in the standard output. |
| `retry-seconds` | integer | `0` | Keep repeating a failed check during this time before it counts as failed. From 0 to 3600. |
| `run` | string | required | Command for the shell of the machine. |
| `timeout-seconds` | integer | `60` | Longest time that one run may take. From 1 to 3600. |

### Check `file`

A file, directory or link. Every declared property must match. The `type` and the `target` of a link are its own, and its owner, its permissions and its content are those of what it leads to.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `contains` | string |  | Text that must appear in the file. A directory has none. |
| `exists` | boolean | `true` | `false` checks that it is absent, so nothing else of it can be asked. |
| `group` | string |  | Owner group. Only for `linux` machines. |
| `kind` | `file` | required | Says which of them it is. |
| `machine` | string |  | Machine of the lab. May be omitted when the lab has only one. |
| `matches` | string |  | Regular expression that must match somewhere in the file. A directory has none. |
| `mode` | string |  | Permissions in octal. Only for `linux` machines. |
| `owner` | string |  | Owner user. Only for `linux` machines. |
| `path` | string | required | Full path. |
| `retry-seconds` | integer | `0` | Keep repeating a failed check during this time before it counts as failed. From 0 to 3600. |
| `target` | string |  | Path that the link points to. Only of a link. |
| `type` | `file`, `directory`, `link` |  | What the path must be. |

### Check `group`

A local group.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `exists` | boolean | `true` | `false` checks that it is absent, so nothing else of it can be asked. |
| `gid` | integer or variable |  | Numeric id. From 0 to 4294967295. Only for `linux` machines. |
| `kind` | `group` | required | Says which of them it is. |
| `machine` | string |  | Machine of the lab. May be omitted when the lab has only one. |
| `name` | string | required | Group name. |

### Check `port`

A network port of the machine.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `from` | string |  | Other machine of the lab that tries to connect. Without it, checks that the machine itself is listening. |
| `kind` | `port` | required | Says which of them it is. |
| `machine` | string |  | Machine of the lab. May be omitted when the lab has only one. |
| `open` | boolean | `true` | `false` checks that it is closed. |
| `port` | integer or variable | required | Port number. From 1 to 65535. |
| `protocol` | `tcp`, `udp` | `tcp` | Transport protocol. `udp` cannot be combined with `from`. |
| `retry-seconds` | integer | `0` | Keep repeating a failed check during this time before it counts as failed. From 0 to 3600. |

### Check `procedure`

How the learner did it, from the record of the programs used in the machine.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `in-order` | boolean | `false` | Whether `used` must have happened in the declared order. |
| `kind` | `procedure` | required | Says which of them it is. |
| `machine` | string |  | Machine of the lab. May be omitted when the lab has only one. |
| `not-used` | list |  | Programs that must not have been used. |
| `not-used[].arguments` | string |  | Regular expression that the arguments, joined by spaces, must contain a match for. |
| `not-used[].program` | string | required | Program name, without path or arguments. |
| `used` | list |  | Programs that must have been used. |
| `used[].arguments` | string |  | Regular expression that the arguments, joined by spaces, must contain a match for. |
| `used[].program` | string | required | Program name, without path or arguments. |

### Check `script`

A script of the certification, run inside the machine. It passes when it ends with exit code 0.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `as-learner` | boolean | `false` | Run as the learner's user instead of as administrator. |
| `kind` | `script` | required | Says which of them it is. |
| `machine` | string |  | Machine of the lab. May be omitted when the lab has only one. |
| `retry-seconds` | integer | `0` | Keep repeating a failed check during this time before it counts as failed. From 0 to 3600. |
| `script` | reference to script | required | Script to run, inside scripts/. |
| `timeout-seconds` | integer | `60` | Longest time that one run may take. From 1 to 3600. |

### Check `service`

A service of the system.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `enabled` | boolean |  | Whether it must start with the system. |
| `kind` | `service` | required | Says which of them it is. |
| `machine` | string |  | Machine of the lab. May be omitted when the lab has only one. |
| `name` | string | required | Service name. |
| `retry-seconds` | integer | `0` | Keep repeating a failed check during this time before it counts as failed. From 0 to 3600. |
| `running` | boolean |  | Whether it must be running now. |

### Check `user`

A local user account.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `exists` | boolean | `true` | `false` checks that it is absent, so nothing else of it can be asked. |
| `group` | string |  | Primary group. Only for `linux` machines. |
| `groups` | list |  | Groups that must include the user. It may belong to others. |
| `home` | string |  | Home directory. Only for `linux` machines. |
| `kind` | `user` | required | Says which of them it is. |
| `machine` | string |  | Machine of the lab. May be omitted when the lab has only one. |
| `name` | string | required | User name. |
| `password` | string |  | Password with which the user enters. A locked account does not have it. Only for `linux` machines. |
| `shell` | string |  | Login shell. Only for `linux` machines. |
| `uid` | integer or variable |  | Numeric id. From 0 to 4294967295. Only for `linux` machines. |

## Errors

| Code | Message |
| --- | --- |
| `missing-file` | The file … is missing or cannot be read. |
| `unexpected-file` | This file has no place in a certification. Check its folder, name and extension. |
| `unsafe-path` | Links and names that do not work on every system are not allowed. Use lower case letters, digits, hyphens and dots. |
| `file-too-large` | The file is larger than … MiB. |
| `unreadable-text` | The file is not text in UTF-8. |
| `null-character` | The character U+0000 cannot be in a text: no system admits it in a command or in a path. |
| `unsupported-standard` | It is written for version … of the standard, and this validator understands …. |
| `toml-syntax` | The file is not valid TOML: …. |
| `missing-key` | … is missing. |
| `unknown-key` | … does not exist here. |
| `newer-key` | … needs `standard = "…"` in certification.toml. |
| `missing-choice` | One of these is missing: …. |
| `conflicting-keys` | These cannot go together: …. |
| `wrong-type` | The value must be: …. |
| `invalid-value` | … is not one of the allowed values: …. |
| `invalid-format` | … does not have the expected form, such as …. |
| `out-of-range` | The value is outside its limit: …. |
| `duplicate-value` | The list has repeated values, or some that look the same. |
| `too-complex` | No application can be asked for so much. The limit is: …. |
| `duplicate-id` | The id … is already used. |
| `unknown-reference` | … does not exist. Expected: …. |
| `invalid-regex` | The regular expression is not valid. |
| `html-not-allowed` | HTML is not allowed in texts. To show … literally, write it between backticks. |
| `nothing-shown` | Nothing of this text can be read. What Markdown takes to draw something, such as # or -, is written between backticks: `#`. |
| `invalid-link` | … cannot be shown or linked. What is shown goes in assets/, with its subtitles in vtt, and links lead to https://, http://, # or a lesson, question set, exercise, exam or file of the certification. Its path is written as it is, without `\` before any sign. |
| `malformed-variable` | … is not well written. Use {{var.name}}, {{param.name}} or {{machine.id.address}}, without spaces. |
| `misplaced-variable` | … cannot be used here. |
| `unknown-variable` | … is not in any of the declared groups of variables. |
| `variable-conflict` | The variable … comes from two groups: …. |
| `variable-cycle` | The variable … depends on itself. |
| `impossible-range` | No value can meet these limits. |
| `not-a-number` | … is not always a number. |
| `misplaced-gap` | … must be exactly once in what is read of the question, which leaves out addresses, descriptions of images and names of code blocks. |
| `misplaced-credit` | The right option already gives all the points. |
| `invalid-network` | … is not a network, such as 10.20.30.0/24. |
| `reserved-network` | … has addresses that every computer keeps for itself, such as those of 127.0.0.0/8. Use a private network, such as 10.20.30.0/24. |
| `no-room` | … has … addresses for machines, and … are connected to it. |
| `invalid-address` | … is not an address of the network …. |
| `duplicate-address` | Another card already has the address …, or can have it with some of the values. |
| `too-many-ends` | The cable … already joins two cards, and it has no more ends. Put a network device in the middle, or use a network with `kind = "ip"`. |
| `parameter-mismatch` | The parameters do not match those of the reused check: …. |
| `ideal-below-minimum` | The ideal amount is lower than the minimum. |
| `no-common-provider` | No environment can run all the machines of this lab. |
| `no-console` | No environment of this lab gives the console of a machine: a container and a cloud do not have it. |
| `missing-shell` | A `simulator` source needs `os = "other"` and a `shell` with `configuration`. |
| `nothing-kept` | All the machines are `clean`, so nothing of what the learner has done would be checked. |
| `missing-credentials` | An image without initialization needs `credentials`. |
| `unclosed-section` | The section … has no `%end`. |
| `machine-needed` | Say in which machine, because the lab has …. |
| `cloud-needed` | The lab does not declare `cloud`. |
| `unsupported-by-system` | … does not work in a machine with system …. |
| `different-scenario` | The exercise … belongs to another scenario. |
| `dependency-cycle` | These exercises have no possible order: …. |
| `no-path` | … can never be done: no exercises that can go together give all that it requires. |
| `not-shareable` | The exercises … and … cannot share machines in an exam: one destroys the result of the other or is prepared over it, or both do the same. |
| `missing-solve` | Another exercise requires what this one gives, so it needs `solve` steps: …. |
| `pass-out-of-range` | The pass mark must be inside the scale, and higher than its lowest score: with that one, a blank exam would pass. |
| `not-enough-items` | This asks for …, and there can be … at most. |
| `incomplete-weights` | Either every section has `weight` or none does. |
| `repeated-item` | … is already in another section. |
| `nothing-scored` | In this section, everything that is picked could be without score. |
| `internet-needed` | The internet is cut, but this needs it: …. |
| `empty-certification` | The certification has no lessons, questions or exercises. |
| `translation-mismatch` | … does not correspond to any text of the original. |
| `translation-variables` | The translation does not use the same variables as the original: …. |
| `folder-mismatch` | The folder must have the same name as the id of the certification: …. |
| `outdated-index` | The index does not match the certifications. Generate it again with `validator index`. |

## Warnings

| Code | Message |
| --- | --- |
| `empty-catalog` | The folder … does not exist, so the catalog offers nothing. |
| `not-installable` | An `iso` is only used in a `learner` source with `installation`. |
| `offline-installation` | … needs a network, and the system is installed without any. |
| `needs-computer` | … does not work in any environment of the lab: a container is not a whole computer, and neither it nor a cloud has cables. |
| `overlapping-networks` | The range of … overlaps with the one of …, and … is in both: without separate routing tables, it does not know through which one to go. |
| `shared-range` | The range of … overlaps with the one of …, or can do it with some of the values. |
| `no-way-in` | The learner cannot enter any machine of the lab: all of them have `learner-access = false`, and this exercise does not give the `console` of any. |
| `unused-file` | Nothing uses this file. |
| `missing-description` | … has no description between the brackets. Whoever does not see it needs one. |
| `unknown-heading` | … leads to a heading that does not exist. |
| `empty-block` | The block … has no content. |
| `uncovered-point` | Nothing covers the point … of the syllabus. |
| `never-drawn` | … is never drawn: `draw` has no room for it and for all that it requires. |
| `same-practice` | `draw` always takes the same exercises. Write others that give the same states, or ask for fewer. |
| `missing-translation` | Texts without translation: …. They will be shown in the original language. |
