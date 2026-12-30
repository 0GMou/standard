# Format, version 1.0

This document says what a certification means. The keys of each file are in the [reference](reference.md), which is generated from the [JSON Schemas](../schemas). To write a certification, start with the [author guide](../author-kit/guide.md).

"Must" marks what an application needs to do to be compatible with the standard.

## Principles

- A certification is a folder of text files that describe. It is not a program. The only code it can contain runs inside the machines of its labs, never on the learner's computer.
- Each thing is defined once and reused by its id.
- Nothing declares which parts of the application are needed. They follow from the content.
- The keys that start with `x-` belong to the author and their tools, in any table with known keys. Applications ignore them, whatever they have.
- Data is TOML 1.1 in UTF-8. Texts are CommonMark with tables, without HTML. Neither of them can have the character U+0000 (`null-character`).

## Folder

| Path | Content |
| --- | --- |
| `certification.toml` | Identity and blocks |
| `lessons/<id>.toml` and `lessons/<id>.md` | Theory |
| `questions/<id>.toml` | Sets of questions |
| `exercises/<id>.toml` | Practical exercises |
| `scenarios/<id>.toml` | A lab, its variables and its starting point |
| `variables/<id>.toml` | Groups of variables |
| `labs/<id>.toml` | Machines and networks |
| `images/<id>.toml` | System images for the machines |
| `checks/<id>.toml` | Reusable checks |
| `exams/<id>.toml` | Mock exams |
| `assets/` | What the texts show. Images: `svg`, `png`, `jpg`, `jpeg`, `webp`, `gif`. Videos: `mp4`, `webm`. Sounds: `mp3`, `ogg`, `m4a`. Subtitles: `vtt` |
| `scripts/` | Scripts for the machines: `sh` for Linux, `ps1` for Windows |
| `files/` | Files to copy to the machines, or for the learner to download. An application only gives the learner those that a text links to |
| `reference/` | Markdown documents that an exam allows |
| `translations/<language>/` | Translations |
| `README.md`, `CHANGELOG.md`, either with `.<language>`, and `LICENSE` | About the certification. Applications ignore them |

Only `certification.toml` is mandatory, together with at least one lesson, question set or exercise. Any other file is an error.

- The name of a data file, without extension, is its id: lower case letters, digits and single hyphens, starting with a letter, and up to 64 characters.
- Names use lower case letters, digits, `-`, `_` and `.`, and avoid the names reserved by Windows. Links are not allowed, nor two names that only differ in their capitals. A path has up to 200 characters.
- Text files have up to 1 MiB. Those in `assets/`, `scripts/` and `files/` have up to 50 MiB.
- The TOML and Markdown files can end their lines as Windows does. An application reads each `\r\n` as `\n`, and does the same with a `sh` of `scripts/` before running it, because in Linux it would be part of the commands. A `\r` written as an escape stays, and the files of `files/` are copied as they are.
- Paths inside the files start at the root of the certification: `assets/network.svg`.
- Changing an id loses the learner's progress in that item.

### Limits

Anyone can publish a certification, so there is a limit for everything that could leave an application without memory or without an answer. They are far from what a real one needs, and the [reference](reference.md) has those of each key. The validator reports the rest as `too-complex`:

| What | Limit |
| --- | --- |
| Files and folders | 10,000 |
| Text files, all together | 64 MiB |
| Values in the TOML files, all together | 1,000,000 |
| Languages of the translations | 100 |
| Variables that a document can use | 1,000 |
| A value of a variable, also when it is composed of others | 32 KiB |
| Texts composed of others, one inside another | 32 |
| A text or a file, once its variables are replaced | Twice the size that its file can have |
| The checks, once those of `checks/` are in the place of each `use` | 64 MiB |
| Different regular expressions, with the values of their variables | 20,000, and 16 MiB |
| What the validator writes to try the values of the variables | 1 GiB |
| Exercises of a certification, when some of them are [alternatives](#order) | 1,000 |
| Exercises that a practice or an exam draws | 200 |
| Exercises that a search tries to find what another one requires | 20,000 |
| Exercises that a search tries to find those of a practice or an exam | 2,000 |
| States that all those searches look at, together | 2,000,000,000 |

An application that reads a certification without the validator must have limits too.

## Versions

Three versions are independent: that of the application, that of the standard and that of the certification.

- `standard` says for which version of the standard the certification is written. An application must read it before anything else. If it does not support that version, it must say so and not install the certification.
- A change of the second number only adds. What is written for a version still means the same in every later one with the same first number, so an application must accept all of them, from 1.0 to its own. A change of the first number may be incompatible.
- Write the lowest version that has what you use: more applications accept it. The validator reports a key that is newer than the declared version (`newer-key`), and the [reference](reference.md) says since when each one exists. What does not say it is of 1.0.
- `version` identifies the content of the certification. Two different contents never share it.
- `revision` belongs to each question and exercise. When it goes up, an item already passed stays passed and the application must tell the learner that it has changed.

## Syllabus

`syllabus`, in `certification.toml`, is the list of what the learner has to know or do, such as the official objectives of an exam. Each point belongs to a block and can keep the `number` of the original document.

- Lessons, sets of questions, questions and exercises say with `covers` which points they work on. A question also works on those of its set.
- The validator warns about a point that nothing covers (`uncovered-point`).
- An application shows how much of each point the learner has done, and after an exam, how much of each one was right. These do not change the score.

`report` is the page where whoever finds a mistake can tell it. Applications show it with the certification.

## Texts

Texts are Markdown where the reference says so, and plain text elsewhere.

- HTML is an error. Applications must also neutralize it, and must show SVG files as images, never as part of the page.
- What Markdown takes to draw something, such as `#`, `-` or `* * * * *`, is written between backticks to be read. A text of a TOML file of which nothing can be read is an error (`nothing-shown`), also a choice of a question that is only blank with some value of its variables.
- Images come from `assets/`. What is between the brackets describes them to whoever does not see them, and the validator warns when it is missing.
- A video or a sound is written as an image: `![Tour of the office](assets/tour.webm "assets/tour.vtt")`. What is between quotes are its subtitles, in WebVTT, and is optional. Applications must show a player, never start it by themselves, and offer the file when they cannot play it.
- Links lead to `https://`, `http://`, a heading of the same page, as `#users-and-groups`, a lesson, as `lessons/<id>.md` or `lessons/<id>.md#users-and-groups`, or a set of questions, an exercise or an exam, as `exercises/<id>.toml`. A link to something of `files/` downloads it. An application must not give a file that no text links to, which can be part of a solution, nor during an exam one that is only linked from a lesson, a hint, a solution, an explanation or an `advice`. That of an `advice` is given with the result.
- The path of a file of the certification is written as it is, without escaping any of its signs: `files/my_file.txt`, and not `files/my\_file.txt` (`invalid-link`). So an application can look for it without reading the Markdown.
- The name of a heading comes from its text without format: in lower case, with `-` in place of each space, and without anything else that is not a letter, a digit, `-` or `_`. One that another heading of the page already has is followed by `-1`, `-2` and so on until it is free, so after `Step` and `Step`, a `Step 1` is `step-1-1`. In a translated page they are those of the translation. The validator warns about a link to one that does not exist (`unknown-heading`).
- A quote that starts with `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or `[!CAUTION]`, alone in its line, is a notice. An application that does not know it shows a normal quote.
- In a TOML file, a text with several lines goes between `'''`, which leaves `\` as it is.

### Translations

The certification is written in the language that `language` declares. `translations/<language>/` repeats the path of each translated file. What is not translated must be shown in the original language.

- A Markdown file is translated whole.
- A TOML file contains only the translated texts, in the same place as in the original. A list of tables with `id` becomes a table whose keys are the ids. A list of texts is replaced whole.
- A translated text must use the same variables as the original.
- The `title` of an image is usually only the name of a system, so it can be left as it is and is not counted as missing. One that says more, such as `Debian 13 without a network`, can be translated as the rest.
- A file of `assets/` or `files/` can have its own translation, such as `translations/es/assets/network.svg`. The texts keep the path of the original, and the learner receives the translated one. The machines always receive the original.

```toml
# exercises/create-user.toml
title = "Create a user"

[[objectives]]
id = "exists"
title = "The user exists"

# translations/es/exercises/create-user.toml
title = "Crear un usuario"

[objectives.exists]
title = "El usuario existe"
```

The files in `variables/` and `checks/` have no visible texts.

## Variables

Each table of a file in `variables/` is a variable. The values of a group are generated together.

- `choice`, `integer` and `string` give a random value.
- `network` gives a network that is part of `pool`. `address` gives an address of one of those networks, by position: in `10.1.2.0/24`, position 10 is `10.1.2.10`.
- `text` composes others.
- `lookup` gives the value that goes with that of a `choice`, such as the port of each service. It must have one for each possible value.
- `distinct-from` prevents two variables of the group from having the same value, whichever of them says it. They need enough values for it (`impossible-range`): two `network` with the same `pool`, for example, need one in which both fit. None can be different from itself.

### Where they are used

| Written as | Becomes |
| --- | --- |
| `{{var.name}}` | The value of a variable |
| `{{machine.id.address}}` | The address of a machine in its first network that is not a `link`, or the one the environment gives it when it has none. If the environment gives it no card either, `127.0.0.1` |
| `{{machine.id.mac}}` | The hardware address of its first card, as `02:1f:3c:00:5a:9e`, or `00:00:00:00:00:00` when it has none |
| `{{resource.id}}` | What identifies a resource that a step makes in the cloud. Only in the `properties` and in the `run` of the steps that come after it |
| `{{param.name}}` | A parameter, only in `checks/` |

They are written without spaces. Any other text between `{{` and `}}` is left as it is, so the templates of other tools do not conflict. The replacement happens once: a value that contains `{{var.name}}` is not replaced again. To show that text literally, use a `choice` variable with it as its only value.

| File | Groups it can use |
| --- | --- |
| Lab | Its own |
| Scenario | Its own and those of its lab |
| Exercise | Its own, those of its scenario and those of its lab |
| Question set | Its own |

Two groups used together cannot repeat the name of a variable. Lessons, exams, images and titles of files do not admit variables, because they are shown before the values exist.

- In a command, the value is inserted as it is. Quote it when it can contain spaces.
- In a regular expression, the value is escaped, so it only matches itself. The expression has to be right with every value that it can have, also when the variable is inside brackets or says how many times something is repeated.
- Where a whole number goes, as a `port`, a `uid` or a `gid`, every value has to be one inside its limits, written only with digits (`not-a-number`, `out-of-range`). In a `choice` or a `lookup`, without zeros in front. One of random `digits` can have them, and is compared as a number: `0123` is 123.
- A script does not change. It receives environment variables: `VAR_NAME`, `PARAM_NAME`, `MACHINE_ID_ADDRESS` and `MACHINE_ID_MAC`, in capital letters and with `_` instead of `-`.
- A copied file changes only with `substitute = true`.
- In a text with Markdown, the value is plain text: what looks like Markdown in it is shown as it is.

An application can show a statement before its values exist, with a gap in the place of each one.

### Repeating a scenario

An application must save the generated values, together with the exact version of the certification, and must be able to use them again. How it generates them is its own decision.

## Labs

- A **lab** describes machines and networks.
- A **scenario** is a lab with variables and preparation steps. While it is open, all its exercises share the same machines and values. This is what links one exercise with the next.
- An **exercise** always happens in a scenario.

`minimum` is not negotiable: without that amount free, the application must not start the lab, and must say what is missing. `ideal` is the most it needs to give.

Networks are private to the lab. Only those with `internet = true` reach the internet. To do so, the application may add an interface with an address of its own to their machines, so these networks should not use 172.16.0.0/12. The range of a network has to be one with every value of its variables, have an address for each of its machines (`no-room`), and leave alone those that every computer keeps for itself, such as 127.0.0.0/8 or 169.254.0.0/16 (`reserved-network`). It can be one of the internet, to imitate a provider, but an application must not change with it how the computer of the learner reaches the real one. An `interface` without `address` receives one from the application.

Two cards of a network cannot have the same `address` with any of the values (`duplicate-address`), so two variables with some position in common need `distinct-from`. The ranges of two networks can overlap, as those of two offices that never see each other. As it can also be a mistake, the validator warns of it, and of those that only overlap with some of the values (`shared-range`), unless it is less than once in a million times: `distinct-from` keeps apart two `network` with the same `prefix`. If a machine has a card in both, it needs separate routing tables to know through which one to go (`overlapping-networks`).

A network with `kind = "link"` is only the cable between its machines: it has no range, and the application neither gives addresses nor prepares its cards. Use it when giving the addresses is part of the exercise, or between network devices. It has two ends, as any cable, so a third card in it is an error (`too-many-ends`). With only one card, it is a loose cable. The cards of a machine are in the order of its `interfaces`, and the application must keep it. Only whole computers can have one: neither containers nor the cloud can.

With `learner-access = false`, the learner does not have the way into a machine, which is reached from another one. Every exercise needs a way in: that of some machine, the `console` of one, an empty machine or the account of a `cloud`. The validator warns when there is none (`no-way-in`).

`pages` are the web pages that a machine serves, such as the one of a server that the learner configures or the panel of a tool. The application opens them in the browser of the learner by the same way in which they enter the machine, so they need `learner-access`, and the network of the lab stays private. The page is asked to the machine itself, in `127.0.0.1` and its `port`. An application must open them in an origin that shares neither data nor cookies with its own pages.

Nobody enters a network device by the network, nor a Linux whose image has `initialization = "none"`. Their pages are asked from another machine of their network in which the learner does enter, in the `address` that the lab gives them. If there is none, the application must say so.

### Empty machines

A machine with `empty = true` has no `image`: nothing is installed in it. It is for the exercises in which the learner prepares what installs others by the network.

- It starts from its disk, and while the disk has nothing, from its networks, in order. Once something is installed, it starts by itself. It can start any system, because Secure Boot is off.
- The application does not give it an address. The one of its `interfaces`, or the one that the application chooses, is only the one that is expected: `{{machine.id.address}}` and `{{machine.id.mac}}` take it to the texts and to the steps.
- The application cannot enter in it, before or after installing it. The learner has its console, and can turn it off and on at any moment. What `learner-user` and `learner-access` say has no effect.
- Nothing can be prepared or checked inside it, and it cannot have `pages` nor be in `console` or `clean`. Another machine can reach it, with `port` and `from`, or with a `command` that asks it something.
- It only has the cards of its networks. A network with `internet` does not give it to this machine: what it needs has to come from another one, or through it.
- Turning off or restarting the lab presses its power button, and cuts its power if nothing in it listens. Going back to a previous state includes its disk.
- When it is the only one without a system, the steps and the checks that do not say their `machine` happen in the other one.
- Neither a container nor a cloud can have one.

### Preparations that take long

With `keep-prepared = true`, the machines are only prepared once, as when several of them form a cluster:

- When the steps `prepare` of the lab end for the first time, the application turns its machines off and keeps their disks. The next labs begin from a copy of them, and only go through the steps of the scenario and of the exercise.
- The values of the variables of the lab are kept too, so they are the same in all of them, and so are the names and the addresses of the machines. What has to be different each time goes in the scenario.
- The machines start again before the scenario is prepared, so everything that `prepare` leaves has to work after a restart.
- A change in the lab, in its images, or in `scripts/` or `files/` prepares it again.
- It only saves time. An application that cannot do it in an environment, or that has no space, runs `prepare` in each lab.

### What the learner provides

Some labs need something that only the learner has, as the key of a subscription. The certification explains it in `[[learner-data]]` of `certification.toml`, and each lab says which ones it needs in `learner-data`. An application must:

- Say which certification asks for it and what for, before asking for it, and do not make the lab without it.
- Keep it in the key store of the system, never in a file, in a record or in the copies. If it is `secret`, it must hide it in everything that the steps write.
- Take it without the spaces at its ends, and with at most 1024 bytes.
- Give it only to the steps `run` and `script` of the labs that ask for it, and of their scenarios and exercises, as the environment variable `LEARNER_ID`, in capital letters and with `_` instead of `-`. It is never written in the text of a command, and the checks do not receive it.
- Run `release` in the machines before deleting them, also when the lab could not be finished. If a step fails, the machines are deleted anyway, and the learner is told.

What the steps leave in the disks of the machines stays there until the lab is deleted.

### Images and environments

Each image lists its `sources`:

| Kind | Environments |
| --- | --- |
| `disk`: the application downloads it and verifies its checksum | Those it lists: `hyper-v`, `kvm`, `proxmox` |
| `learner`: the learner provides it, because its license prevents sharing it | Those it lists |
| `container` | `container` |
| `cloud` | `cloud:<service>` |
| `simulator`: a device that the network simulator of the learner already has | `simulator:<service>` |

With `learner`, an application must check that the file is what `format` says before using it: a whole disk with the system already installed, or its installer (`iso`). If the source has `admitted`, the application calculates the SHA-256 of the file and only accepts those of the list. If it does not match, it must say which files are admitted. Without `admitted`, any disk is. The list makes sure that everyone has the same system, but it has to be updated with each file that the manufacturer publishes.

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
  { name = "system-10.2-x86_64-kvm.qcow2", checksum = "sha256:…" },
]
```

An application may let the learner use a disk of their own in place of any `disk` source, if they ask for it.

An installer needs `installation`, which says how the system is installed without anyone in front:

```toml
[[sources]]
kind = "learner"
id = "official-installer"
providers = ["hyper-v", "kvm", "proxmox"]
url = "https://vendor.example/downloads"
format = "iso"
instructions = "Sign in with your account and download the complete installer (DVD)."
installation = { kickstart = "files/system.ks", disk-gib = 20 }
```

In Windows there is no file to write, because only the edition changes. The application writes the rest. It installs the first edition of the list that the installer has, and never judges its license:

```toml
installation = { editions = ["Windows Server 2025 Standard (Desktop Experience)"], language = "en-US", disk-gib = 64 }
```

The name of an edition is that of the installer, which has its own in each `language`: in the one in Spanish, `Windows Server 2025 Standard (experiencia de escritorio)`. It is written with letters without accents, digits, spaces and `( ) . , -`.

The application installs it once in a machine of its own, and the disk that results is the image of every lab. What it must do:

- The answers are untrusted, as the scripts are: they only reach that machine, which has no network and none of the folders of the computer. The installer must have all the packages.
- After the answers of the certification it adds its own, which win: to ask nothing, to install from the disc itself, to turn the machine off at the end, and what it needs for the first start of each lab, which is cloud-init in Linux. It also removes what must be different in each machine, such as its keys and its identifier.
- The disk is only used if the installation says that it has ended well. If it fails, takes too long, is cancelled or the computer turns off, the disk is deleted and the next time it starts from the beginning.
- Without `admitted`, any installer that has the system is good. With it, only its checksum is looked at, and not where it comes from.
- A change in the answers or in the installer is another image.

A lab can run in the environments that all its machines have in common. An application converts the format of a disk when its environment needs another one.

An environment can need another processor than the rest, as a cloud that only has Arm machines. Then the source for it declares its own `architecture`, and the exercises have to work with both.

A container is not a whole computer. It has no services, no extra disks, no `nested-virtualization` and no record of the programs that the learner uses, so an exercise with any of them needs a disk. The validator warns when the lab has no other environment (`needs-computer`), as it does with a `link` that only a container or a cloud could have. An application may also refuse to use containers in a mock exam. What runs in a container is lost when its lab is saved or goes back to a point: only its files stay. To check the `password` of a user, its image needs PAM, Perl or BusyBox, and almost all of them have one.

The application needs a way into each machine. With `cloud-init` or `windows-unattend` it prepares its own user on the first start. With `none` it uses `credentials`, which must be the public ones of the image.

#### Firmware

`firmware` says how the disk of an image starts. With `uefi`, which is the default, the disk must have what a computer with UEFI needs. Secure Boot can be on for `linux` and `windows`, whose systems are signed, and must be off for `other`. With `bios`, it starts as an old computer, which is the only way for some network devices and old systems.

- It does not count in a container, in a cloud or in a simulator, which start their systems in their own way.
- The installers always run with `uefi`, so an image with `installation` cannot have `bios`. Neither can one with a `disk` or `learner` source for `arm64`, whose computers do not have it.
- An environment that cannot start a machine as its image says must say so before making the lab, and not try the other way.

### Windows

- The user of the learner and the administrator that Windows always has receive the same password, which is another one in each lab, and the application shows it. All the machines of a lab have the same one, so that they recognize each other without a domain.
- The learner can enter from a terminal, and an application should also offer the desktop.
- The adapters are named after their network: that of `lan` is called `lan`.
- `run` is a command of Windows PowerShell, and `script` is one of its scripts. As in Linux, a `run` ends as its last order does, and the errors of the previous ones do not stop it. With `$ErrorActionPreference = 'Stop'` they do.
- What needs a restart is a step with `restart = true`, as a new domain. The next step begins when the machine answers, but some services can still be starting.
- `procedure` and `tool-limits` count both the programs and the cmdlets of PowerShell. An `alias` counts as its cmdlet. What PowerShell runs by itself to complete a name with the Tab key does not count.
- A file that is checked can have any of the marks that Windows puts at the start of a text. Without one, it is read as UTF-8 or, if it is not, with the code page of the system, which is what `Set-Content` writes.
- An evaluation ends one day. The application asks the system when, and tells the learner.
- An evaluation of a client, such as Windows 11, has to be activated from the first day, or it turns
  itself off every hour. Windows does it alone if its machine has `internet`. A server has ten days.

### Network devices and other systems

A machine with `os = "other"` has no way to run a program of the application, so everything happens in its console, as with a cable. The learner receives that same console. `shell` in its image says how to talk with it:

```toml
os = "other"
credentials = { user = "admin", password = "admin" }

[shell]
prompt = '[>#] ?$'                          # it waits for a command
begin = ["disable", "enable", "undebug all", "terminal length 0"]   # before any other command
error = '^% '                               # the command was wrong
notice = '^% (Use|Warning)'                 # it looks like an error, and only warns of something
answers = [{ when = '\[yes/no\]: $', write = "no" }]   # before it waits for a command
save = ["write memory"]                     # what it has now is not lost when it is turned off
configuration = "show running-config"       # all that it needs to be again as it is now
saved-configuration = "show startup-config" # what it would have if it was turned off now
```

- The application waits at most `start-seconds` for `prompt`, and answers with `credentials` if it is asked for a user or a password. If the learner changes them in an exercise, that exercise has to say it in its own `credentials`: the application tries all of them.
- What a device asks in the middle of a command is accepted as it is proposed, with the key Enter.
- Before `begin`, the application ends the sessions that the learner has left open in the console, such as one with another device, and enters again if it is asked for a user or a password. Give up the permissions before asking for them, as `disable` does here. Otherwise, a password that the learner has changed is not asked for until the device starts again, and only then is it known that nobody else can enter.
- What a device writes by itself gets mixed with its answers. Turn off in `begin` what the learner can have left on, as `undebug all` does here, and never with a command that stays in the configuration.
- A step `run` writes each of its lines as a command, and waits for `prompt` after each one. A check `command` does the same: its output is everything written between the commands and the last `prompt`, and its exit code is 1 if a line of the output matches `error` and not `notice`, and 0 if none does.
- Only `run` works in the steps, and only `command` in the checks.
- Restarting a device, as with `reboot`, is cutting its power: what the learner has not saved is lost.
- A device has no environment variables, so its steps do not receive those of the machines (`MACHINE_`) nor those of the learner (`LEARNER_`).
- The application does not give addresses to its cards. `{{machine.id.address}}` is the one that it should have.
- An image without `shell` can be in a lab, but no exercise can prepare it or check anything inside it. Another machine can reach it, with `port` and `from`.

#### Simulators

The license of some devices only lets them run inside the simulator of their manufacturer. The source `simulator` asks for one of them by the name that it has there, and nothing is downloaded:

```toml
[[sources]]
kind = "simulator"
service = "cml"     # Cisco Modeling Labs
node = "iol-xe"
```

- All the machines of the lab have to be in the simulator, also the computers that go with the devices, and all of them are used through their console.
- A simulator does not keep the memory of a device. To go back to a previous state, the application deletes what the device has and gives it the text that `configuration` wrote then. Only what is in that text comes back. In a Cisco switch, for example, the VLANs are in it with `vtp mode transparent`, and the keys of SSH never are.
- Before saving a lab or keeping one of its states, the application runs `save`. A device without `save` keeps nothing on its own, so the application gives it back what `configuration` wrote each time it is turned off.
- In a mock exam with `reboot`, what the learner has not saved has to be lost, and by then the application has already run `save`. That is why it asks for `saved-configuration` first, and starts the device with that text to grade it. Without `saved-configuration`, nothing is lost.
- The simulator decides the memory and the processors of each device. Those of the lab only tell the application how much has to be free.
- The free edition of `cml` turns on 5 devices at once, and 5 more computers. A lab for everyone has to fit in that.

### Cloud

`cloud` in a lab asks for an isolated space in the learner's own account. The application manages the keys. It must never give them to the certification, to its machines or to its scripts. It must show `permissions` before installing, in the language of the learner if they are translated.

`resources` lists the types of resources that the exercises make. The application only lets the learner make those, and it deletes everything of those types that appears in the space. Whoever writes the certification must list everything that an exercise needs, and only types that can be listed and deleted.

A step can make a `resource`, so that an exercise begins with something already made or can be solved for another one that requires it:

```toml
[[prepare]]
resource = "AWS::EC2::VPC"
id = "network"
name = "office"
properties = { CidrBlock = "10.20.0.0/16" }

[[prepare]]
resource = "AWS::EC2::Subnet"
name = "desks"
properties = { CidrBlock = "10.20.30.0/24", VpcId = "{{resource.network}}" }
```

- `resource` must be in `resources`. The application makes it with `properties` and calls it `name`, and with the same permissions that the learner has in the lab. With `aws`, it adds the tag `Name` if no property has that name.
- `{{resource.id}}` is what identifies that resource in the provider, whoever has made it: the application looks for one of its type with its `name`. This way it also works when the learner has done the previous exercise. So in the steps of a lab, of one of its scenarios and of all its exercises, the same `id` always has the same `resource` and `name` (`duplicate-id`).
- A step can name what is made before it: by the lab, by its scenario, by another exercise of the scenario or by an earlier step of its own (`misplaced-variable`).
- The types that manage keys or permissions, as `AWS::IAM::Role`, must be refused: with one of them, a certification could do anything in the account.
- Going back to a previous state of a lab deletes everything in the space, and makes again what the exercise needs.

A lab can have `cloud` and machines at the same time, for what is managed from a computer or joins both sides:

- The machines run in any environment that can have them, and what the steps with `resource` make is in the account. Each check looks at its own side.
- The steps run in the order in which they are written, whichever side they are for. The `run` of one that comes later can name with `{{resource.id}}` what another one has made.
- The application does not take the key of the account to the machines. If an exercise needs it there, the learner copies it from the application. A machine that has to reach the account needs a network with `internet`.
- Going back to a previous state empties the account, so the machines go back to their beginning too, and everything is prepared again. If `prepare` of the lab makes no `resource`, their beginning is how it leaves them, and it does not run again.
- An application may refuse to use one of these labs in a mock exam. It must say so before the exam begins.

An image of a provider can have a larger disk than the one that a machine asks for. Then the machine has the disk of the image, and costs what that disk costs.

## Exercises

### Steps

`prepare` and `solve` are lists of actions inside a machine: `run` a command, run a `script`, or copy a `file`. In a lab with `cloud`, they can also make a `resource`. They run in order, as administrator unless `as-learner` is true. With `restart`, the machine restarts after that step. If one ends with an exit code other than 0, the preparation has failed: the application must say so and not grade the exercise.

The path of a step or of a check is always whole. In Linux it starts with `/`. In Windows, with a drive, as `C:\Windows`, with another computer, as `\\server\folder`, or with a variable of the system, as `%ProgramData%\site`. It can also start with a variable of the certification.

The administrator always writes a `file`, and the folders that are missing in its path. With `as-learner`, the file then belongs to the learner, unless `owner` says someone else.

In Windows, if the learner has changed their password, what runs with `as-learner` may be left without what needs it: other computers of the network and what the system encrypts for them.

The steps run in this order: `prepare` of the lab, `prepare` of the scenario, and `prepare` of the exercise just before it begins.

### Consoles

An exercise about how a machine starts, such as a `root` password that nobody knows or a line of `/etc/fstab` that stops the system, says it with `console`:

```toml
console = ["server"]

[[prepare]]
machine = "server"
run = "echo \"root:$(head -c 18 /dev/urandom | base64)\" | chpasswd"
```

The application then does this:

- It leaves the menu of the start and what the system says in sight in the serial port of those machines, whatever their image has. The menu waits for ten seconds.
- After `prepare`, it takes the learner out of them and turns them off and on. Nobody waits for them to start, because maybe they cannot.
- The learner only has their console, and can turn each one off and on. Once the exercise is achieved, they enter as always.
- It always restarts them before checking. One that does not answer then fails the objectives that ask it something.

An exercise with `console` can also have `solve`. It runs right after `prepare`, before the machine is turned off, so it only has to undo what `prepare` broke. If an exam shares its machines, those of a console are only used through it until the end.

### Clean machines

Some exercises ask for something that does the work by itself, such as a playbook or a script. To know that it does, and not that the learner did it by hand, it has to be tried again:

```toml
clean = ["web1", "web2"]

[[apply]]
machine = "control"
as-learner = true
run = "cd ~/site && ansible-playbook site.yml"
timeout-seconds = 600
```

- `clean` are the machines that are checked as the exercise gave them, after its `prepare`. The others stay as the learner left them, so what the learner made has to be in one of those (`nothing-kept`).
- `apply` are steps that run before each check, once those machines are clean. One that fails is a result: no objective is achieved, and the learner sees what it said.
- With `reboot = true`, the restart goes after `apply`.
- After the check, the learner gets back every machine as they left it. Their sessions can end, so the application must tell them.
- Where going back to a point stops what is running, as in a container or in a cloud, only the machines of `clean` go back. The others are not touched, so what `apply` does in them stays: it has to be possible to repeat it.

They cannot be used with `console`, nor in a lab with `cloud`. `clean` and `apply` can be used one without the other.

### Order

The exercises of a scenario are linked by states, which are names that the author chooses, such as `user` or `administrator`:

- `gives`: what the exercise leaves for others. Its own name is also a state that it gives.
- `requires`: what must be there when it begins. For each state that the learner has not reached in this scenario, the application runs the `prepare` and the `solve` of an exercise that gives it. That is why whoever gives a required state must have `solve` (`missing-solve`).
- `undoes`: what it destroys. It goes after the exercises that give it and after every one that requires it.

There must be an order that meets the three keys in every scenario (`dependency-cycle`), and a way of reaching each exercise (`no-path`). With many alternatives, a way can exist and take too long to find. The validator gives up at the [limits](#limits) and says `too-complex`, because an application would not find it either. A lower `order` in the exercises that must be chosen makes it sooner.

Two exercises are **alternatives** when they give the same state, or when both require and undo the same one: they are two ways of taking the same step. An application never draws two together, and never solves one when the other is done. If the learner has already done one and wants the other, or wants one that needs something already undone, the application recreates the scenario with the same values.

### Practices that are drawn

Without `draw`, the learner chooses any exercise of the scenario. With it, each practice has some of them, drawn at random: `draw = { accounts = 3, files = 2 }` takes three of the block `accounts` and two of `files`, and those of another block never come out (`never-drawn`). The application must:

- draw exactly as many as it says, without two alternatives. The validator checks that it is possible (`not-enough-items`);
- when an exercise comes out, bring also what it requires while there is room. If something is still missing, it is solved before the exercise that needs it;
- give them in an order that respects `requires` and `undoes`;
- save what it has drawn together with the values, and be able to repeat both.

It should prefer the exercises that the learner has done fewer times, and not give the same ones twice in a row if there are others.

### Objectives

An objective has `checks`, `accepted` or both, and it is achieved when everything that it has is right.

`accepted` is for what the learner finds out in the machines, such as the address of an attacker or what a hidden file says. The learner writes it in the application, next to the title of the objective, which has to say what to write:

```toml
[[objectives]]
id = "attacker"
title = "Address from which the attacker entered"
accepted = ["{{var.attacker}}"]
```

- It is compared as the answer of a `text` question. One that is blank or wrong only means that the objective is not achieved: it never takes points away.
- The application says that it is not right, but not what was expected. In an exam, it says nothing until the end, and the answer can be changed while the learner can go back to the exercise.
- With variables, each learner has to find something different.

### Checks

An objective needs all its checks to pass. A check must not change the machine.

- A check of the final state looks at how the machine is, without caring how the learner did it. It is every kind except `procedure`.
- `procedure` looks at which programs were used. An objective can combine both.
- A program ended by a signal has the exit code 128 plus its number, as in a shell: 137 when the signal is 9.
- In a check `file` of a link, `type` and `target` are those of the link itself, and its owner, its permissions and its content are those of what it leads to.
- With `exists = false`, a check says where to look and nothing else, because nothing more can be asked of what is absent. Only a link has `target`, and a directory has neither `contains` nor `matches`.
- `reboot = true` restarts the machines before checking.
- `retry-seconds` repeats a check that fails until it passes or the time ends.

`advice`, in an objective, says what to review when it is not achieved, with links to the lessons if they help. It is shown with the reasons, only after checking, so it can talk about the solution. In an exam, it is only shown with the full result.

To reuse checks, a file in `checks/` declares its `parameters` and the exercise fills them in:

```toml
# checks/web-page.toml
parameters = ["port"]

[[checks]]
kind = "port"
port = "{{param.port}}"

# exercises/publish.toml
[[objectives.checks]]
use = "web-page"
with = { port = "{{var.port}}" }
```

A value that is only a parameter keeps its type: with `port = 80`, the check receives a number.

### Record of the procedure

An application may record the programs used in a lab only when the certification has a `procedure` check or `tool-limits`. It must tell the learner, keep the record on their computer and delete it with the lab, because it can contain passwords. It can record only the programs that are named there. What a session starts by itself when it opens, or a scheduled task, was not used by the learner. If the learner has turned off or deleted what the record is made with, nobody knows what was used: the `procedure` check is not achieved, and the application must say why.

Nothing records what is written in the console of a device (`os = "other"`) or of an empty machine. A `procedure` check there is an error (`unsupported-by-system`), and so is `tool-limits` when no machine of the lab, or of the labs of the exam, has a record. If only some have it, the limits are for those.

### Regular expressions

They follow the syntax of the [regex](https://docs.rs/regex/latest/regex/#syntax) library, without references or look-around. They match anywhere in the text unless they use `^` or `$`. The last line break of the text does not count, and the lines of Windows are read as if they ended like those of Linux, without `\r`. The escaped characters of a value are ``\ . + * ? ( ) | [ ] { } ^ $ # & - ~``.

## Questions

| `kind` | Needs | Optional |
| --- | --- | --- |
| `single` | `options`, `answer` | `shuffle` |
| `multiple` | `options`, `answers` | `shuffle`, `grading` |
| `order` | `options`, in the right order | `grading` |
| `match` | `pairs` | `decoys`, `grading` |
| `text` | `accepted` | `case-sensitive` |
| `number` | `value` | `tolerance`, `unit` |
| `gaps` | `gaps`, and `{{gap.id}}` in `text` | `case-sensitive`, `grading` |
| `hotspot` | `image`, `areas`, `answers` | `grading` |

- The application always shuffles the options of `order`, the right side of `match` and the choices of a gap.
- In `single`, a wrong option with `credit` gives that part of the points. It is for the questions that ask for the best answer among several that work.
- In `single` and `multiple`, each option can have its own `explanation`, which is shown with the one of the question.
- An `order` has three options or more. With two, whoever sees that the one shown is wrong already knows the answer.
- Each gap is once in the text, which can be a sentence, a command or a whole file between code fences. It has to be in what is read: in an address, in the description of an image or in the name of a code block nobody could complete it (`misplaced-gap`). With `decoys` it is chosen from a list, and without them it is written. The translation of the text must have the same gaps.
- The areas of a `hotspot` are always marked over the image, and can also be chosen with the keyboard by their `title`. If only one is right, only one can be chosen.
- With `together = true`, an exam takes the whole set and shows it in its order. The set counts as one item for `count`, and cannot have a quota.
- With `count`, each attempt of practice has that many questions of the set, picked at random. An application should prefer those that have been asked fewer times. An exam does not look at it, and it cannot go with `together`.
- A right answer has something written, because a blank one is never right. Neither it nor a choice can be left without anything by the values of the variables, in any language.
- Whoever answers has to be able to tell the choices apart, so two that look the same are an error (`duplicate-value`): two options, two left sides, two areas by their `title`, or one of `decoys` and another choice. What is compared is what can be read, with its capitals: `**A**` and `A` are the same, and `-r` and `-R` are not. Several pairs can share their right side if it is written in the same way, and then it is only one choice. In a gap, `decoys` are compared with `accepted` as an answer is. A translation must meet this too. In `single`, `multiple` and `order`, neither can two options be the same with some of the values: with a `port` that can be 80, `{{var.port}}` cannot go with `80`. Two variables that can share a value need `distinct-from`. This is only looked at in options that are a single variable, or have none.

## Exams

An exam is divided into sections. Each one takes all its questions and exercises, or as many as `count` says, at random. With `quotas`, it first takes from each set as many questions as it says, at random, and `count` picks from what they leave. So with both, a quota is the most that a set can give, and the quotas can add up to more than `count`.

With `draw`, a section takes from each block as many exercises as it says, and all its questions, or those of its `quotas`. It cannot go with `count` (`conflicting-keys`). Two alternatives never come out in the same exam, and with `shared-machines` neither do two that depend on each other, so a mistake in one never takes away the points of another. What a task requires is already solved when it begins. So that each attempt is as hard as the others, an application should draw several times and keep one whose `minutes` and `level` add up to about the average: `easy` counts as 1, `medium` as 2 and `hard` as 3.

- `navigation` says whether the learner can go back: always (`free`), only inside each section (`by-section`) or never (`forward-only`).
- A section with `duration-minutes` has its own time inside that of the exam. When it ends, what was answered stays and the next section begins. The time that is left is not added to the next one.
- After a section with `break-minutes` the learner can rest for that long, with both clocks stopped and without seeing anything of the exam. The learner decides when to go on. The rest after the last section does not happen.
- `allowed-material` in a section says which of the exam's material may be consulted in it. An empty list means none.
- Hints, solutions and explanations are never shown during an exam.
- An exercise that was picked without one it requires is prepared as in practice.
- Each exercise has its own machines, or its own state of them, so what is broken in one does not affect the others. With `shared-machines = true`, those of the same scenario happen in the same machines, as in the exams with a single environment. The application prepares all of them before the clock begins, in an order that respects `requires`, and checks them together at the end. That is why an exercise cannot share machines with one that it `undoes`, nor with one that it `requires` if it has a `prepare`, nor with one that is only required through another that is not in the exam, nor with an [alternative](#order) (`not-shareable`).
- When it is handed in or the time ends, the application must stop the learner's access and freeze the labs before checking them.
- `computer-offline` needs the learner to accept it. If they do not, the application cuts only the lab.
- `scored = false` marks items that do not count. The learner must not be told during the exam. Whatever is picked at random, each section needs something that counts (`nothing-scored`).
- `deliverable` is written work that the learner reviews with a checklist. It never changes the score.

### Score

1. Each question gives a fraction of its `points`:

   | Question | Fraction |
   | --- | --- |
   | Any, with `all-or-nothing` | 1 if it is completely right, 0 if not |
   | `multiple`, with `partial` | (right options chosen - wrong options chosen) / right options, and never less than 0 |
   | `order`, with `partial` | Options in their right position / options |
   | `match`, with `partial` | Right pairs / pairs |
   | `gaps`, with `partial` | Right gaps / gaps |
   | `hotspot`, with `partial` | The same as `multiple`, with its areas |
   | `single`, with an option that has `credit` | Its `credit` |

2. An answered question with fraction 0 subtracts `penalty` × its `points`. If the exam has its own `penalty`, it takes the place of that of every question, also when it is 0. A blank question gives 0.
3. An exercise gives the points of its achieved objectives. With `all-or-nothing`, it gives them only if all are achieved.
4. Breaking a `tool-limits` with `on-breach = "fail"` leaves the exercise, or the whole exam, with a result of 0.
5. The result of a section is its points divided by the points it could give, without the items with `scored = false`, and never less than 0. A section where nothing counts is left out.
6. The result of the exam is the same division over all the sections together. If they have `weight`, it is the average of their results with those weights.
7. The score is `minimum + result × (maximum - minimum)`. It passes when it is equal to or higher than `score`, before rounding, and no section with a `minimum` has a lower result than that percentage. `score` is higher than `minimum`, because with the same one a blank exam would pass.

How an answer is compared:

- A question is blank when nothing is chosen or written in it. In `match` and `gaps`, when all its parts are. If only some are, those are wrong and the question is answered.
- In `text` and `gaps`, the space at both ends does not count, several spaces together are one, and neither do capitals count, unless `case-sensitive` is true. Everything else does. A gap that is chosen from a list is compared in the same way.
- In `match`, a pair is right when its choice is written as its `right`, so the pairs that share it can exchange theirs.
- A `number` is written with digits, and can have a sign, decimals after a point or a comma, and an exponent, as `3e-1`. There is no separator of thousands. Anything else is a wrong answer. It is right when it is as far as `tolerance` from `value`, or less.
- A computer does not keep the decimals exactly, so a difference as small as that does not make anything wrong: a `number` admits a little more than its `tolerance`: 10⁻¹⁵ × the largest of 1, `value`, `tolerance` and the answer, all of them without sign. So 4294967294 is never 4294967296. A score passes if it is below the mark by up to 10⁻⁹ of the scale, and a section, by up to 10⁻⁹ of its result.

The [conformance cases](../conformance/README.md#the-score) have examples of all this.

Real exams do not always publish how they calculate their scale. `official = false` tells the learner that the pass mark is an estimate.

Example: a scale from 100 to 1000 with two sections of weight 40 and 60, and results 0.5 and 0.8. The result is (40 × 0.5 + 60 × 0.8) / 100 = 0.68, and the score is 100 + 0.68 × 900 = 712.

## Parts of the application

They follow from the content. The complete form of a certification lists them in `modules`:

| Name | When |
| --- | --- |
| `theory` | There are lessons |
| `tests` | There are questions |
| `practice` | There are exercises |
| `exam` | There are exams |
| `floating-timer` | An exam has `timer = "floating"` |
| `internet-cut` | An exam has `internet` other than `allowed` |
| `hints` | An exercise has `hints` or `solution` |
| `procedure-log` | There is a `procedure` check or `tool-limits` |
| `reference-material` | An exam has `allowed-material` |
| `deliverable` | An exercise or an exam has `deliverable` |
| `lab-map` | A lab has several machines or networks |
| `license-notices` | An image has `license` |

## Catalogs

A catalog is a folder that can be read over HTTPS, such as a public repository:

| Path | Content |
| --- | --- |
| `catalog.toml` | Name and description |
| `index.json` | Generated with `validator index` |
| `certifications/<id>/` | One certification per folder, named after its id |

The index has everything an application must show before installing: card, version of the standard, machines, memory, disk, internet, downloads, licenses and cloud permissions, and their texts in each language to which they are translated. It also lists every file with its size and its SHA-256. The [reference](reference.md#indexjson) has its keys.

- Its `standard` is only that of `catalog.toml`. What an application can read is decided by the one of each certification, so a catalog can have some for a new version without hiding the others.
- Without `certifications/` it offers nothing, which is right only in a new one (`empty-catalog`). If its index has certifications, or the folder cannot be read, the validator does not write another index.
- A later version can add keys to it. An application ignores those that it does not know, and those that start with `x-`.

- To install, the application downloads the files of the index, relative to `folder`, and verifies them. If one does not match, it installs nothing.
- What the index says is only a promise of who wrote it. After downloading a certification, and before installing it, the application must check that what it showed is what the certification asks for: its machines, its internet, its licenses and its cloud permissions, also as they are translated.
- An entry that an application cannot read does not leave the learner without the others.
- A certification is identified by the address of its catalog and its id. Two catalogs can use the same id.

## Safety

Anyone can publish a certification, so an application must:

- run commands and scripts only inside the machines of the lab;
- never open a downloaded disk from the learner's system;
- resolve every path inside the folder of the certification;
- show what the lab needs before installing it;
- keep keys away from the certification and from the logs;
- write down each resource before creating it, to be able to delete it after a failure.

## Compatibility of an application

An application reads the standard correctly when, for the [conformance cases](../conformance), it accepts the valid certifications with the expected complete form, rejects the invalid ones and gives the same points and scores.
