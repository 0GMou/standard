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

- **Ask for the disk rather than for the ISO.** An ISO is the installer, and it has to be [installed first](#installing-the-system-from-its-iso). The disk (`.qcow2`, `.vhdx`, `.vhd` or `.raw`) already has the system installed. Manufacturers usually publish it for virtual machines or for the cloud, with cloud-init.
- **`admitted` is optional.** With that list, the application calculates the SHA-256 of the file and only admits those that are in it. Add a line for each file that you have tried, and another one when the manufacturer publishes a new one. Without the list, any disk is admitted.
- **Copy the checksum from the official page**, and make sure that it is the one of the disk and not the one of the ISO.

### Installing the system from its ISO

This is for Linux; [Windows](#windows) does not need any file. If the manufacturer only gives the installer, or if you want to decide how the system is installed (partitions, LVM, packages, SELinux…), use `format = "iso"` and put the answers for the installer in a file of the certification. The application installs it by itself once and keeps the disk, which is used in every lab.

```toml
[[sources]]
kind = "learner"
id = "official-installer"
providers = ["hyper-v", "kvm", "proxmox"]
url = "https://vendor.example/downloads"
format = "iso"
instructions = "Sign in with your account and download the complete ISO (DVD)."
installation = { kickstart = "files/system.ks", disk-gib = 20 }
admitted = [
  { name = "system-10.1-x86_64-dvd.iso", checksum = "sha256:…" },
]
```

```text
# files/system.ks
lang en_US.UTF-8
keyboard us
timezone UTC --utc
rootpw --lock
zerombr
clearpart --all --initlabel
autopart --type=lvm

%packages
@^minimal-environment
%end
```

- **Only for the Red Hat family**, which is the one that reads [kickstart](https://docs.redhat.com/en/documentation/red_hat_enterprise_linux/10/html/automatically_installing_rhel/index).
- **Ask for the complete ISO (DVD), not for the boot one.** It is installed without a network, so `url`, `rhsm` and anything that downloads or registers the system do not work. A subscription is not needed to install it either.
- **The application adds its own part at the end**: to install from the disc, to ask nothing, to turn off when it ends, cloud-init and the boot console. Do not write it yourself.
- **Do not write private passwords.** The application creates the user of the learner in each lab.
- **Leave here what is common to every lab.** What has to be repaired or configured in an exercise, such as a forgotten password or a wrong `/etc/fstab`, goes in the `prepare` steps of the scenario or of the exercise: each one then begins in its own way without installing again.
- **If the exercises install packages**, the system without a subscription has nowhere to get them from: copy the needed ones from the disc in a `%post --nochroot`, where it is in `/run/install/repo`, and declare a repository with them.
- **Try it whole** each time you change it: a change installs the system again.

## Other scenarios

Each file begins with its path, and goes with the example. Every key is in the [reference](../docs/reference.md).

| What the exam asks for | How it is written |
| --- | --- |
| One or several Linux machines | As in the example, with more `[[machines]]` and a network in `[[networks]]` |
| A network that the learner has to configure | A [link without addresses](#a-network-without-addresses) |
| Working in a cloud | A [lab in the account of the learner](#the-account-of-the-learner-in-a-cloud) |
| A system with a license | A [`learner`](#systems-that-the-learner-provides) source |
| Windows machines, or a domain | An image with [`editions`](#windows), and `restart = true` in the steps that need it |
| A network device | An image with [`shell`](#network-devices) |
| Several tasks on the same machines | A mock exam with [`shared-machines`](#mock-exams-on-the-same-machines) |
| Knowing which tool was used | The check `procedure`, or `tool-limits` to forbid it |
| That it still works after a restart | `reboot = true` in the exercise |
| A machine that does not start, or whose `root` password nobody knows | `console = ["server"]` in the exercise, and break it in `prepare` |
| Reading documentation in the exam | Texts in `reference/`, which the learner opens during the mock exam |

### The account of the learner in a cloud

```toml
# labs/account.toml
title = "Your account"

[cloud]
service = "aws"
permissions = ["Create and delete networks and their parts, in one region"]
resources = ["AWS::EC2::VPC", "AWS::EC2::Subnet"]
```

```toml
# scenarios/account.toml
title = "Your account"
lab = "account"

# It exists when the exercise begins.
[[prepare]]
resource = "AWS::EC2::VPC"
id = "network"
name = "office"
properties = { CidrBlock = "10.20.0.0/16" }
```

```toml
# exercises/divide-network.toml
block = "accounts"
title = "Divide a network"
scenario = "account"
statement = "In the network `office`, create the part `desks`, with the range `10.20.30.0/24`."

[[solve]]
resource = "AWS::EC2::Subnet"
name = "desks"
properties = { CidrBlock = "10.20.30.0/24", VpcId = "{{resource.network}}" }

[[objectives]]
id = "desks"
title = "The part exists"
checks = [{ kind = "cloud-resource", resource = "AWS::EC2::Subnet", name = "desks", properties = { CidrBlock = "10.20.30.0/24" } }]
```

- The application makes what is in `prepare`, grades what there is in the account and deletes it at the end. `{{resource.id}}` is what identifies in the cloud a resource that is already made.
- An exercise with `requires` goes on from what the previous one left. If the learner skips it, the application makes it with its `solve`.
- `resources` are the types that the learner can make, with the name that [CloudFormation](https://docs.aws.amazon.com/AWSCloudFormation/latest/TemplateReference/aws-template-resource-type-ref.html) gives them. Write only the ones that are needed: they are also the permissions. The application refuses those that manage keys or permissions, as `AWS::IAM::Role`.
- **It can cost money to the learner.** Choose free resources whenever you can, and say it in the statement when they are not.
- The application only does these labs with `aws`.

### A network without addresses

```toml
# labs/cable.toml
title = "Two machines and a cable"

[[networks]]
id = "cable"
kind = "link"

[[machines]]
id = "left"
image = "debian"
cpus = { minimum = 1, ideal = 1 }
memory-mib = { minimum = 512, ideal = 1024 }
disk-gib = 4
interfaces = [{ network = "cable" }]

[[machines]]
id = "right"
image = "debian"
cpus = { minimum = 1, ideal = 1 }
memory-mib = { minimum = 512, ideal = 1024 }
disk-gib = 4
interfaces = [{ network = "cable" }]
```

The cards have no address, and giving it is part of the exercise. A lab can have links and normal networks at the same time. It does not work in containers nor in a cloud.

### Windows

```toml
# images/windows-server.toml
title = "Windows Server 2025"
os = "windows"
architecture = "x86-64"
initialization = "windows-unattend"

[[sources]]
kind = "learner"
id = "evaluation"
providers = ["hyper-v"]
url = "https://www.microsoft.com/evalcenter/download-windows-server-2025"
format = "iso"
instructions = "Choose the ISO in your language, fill in the form and download it."
installation = { editions = ["Windows Server 2025 Standard (Desktop Experience)"], language = "en-US", disk-gib = 64 }

[license]
name = "Windows Server"
url = "https://www.microsoft.com/evalcenter/download-windows-server-2025"
notice = "The evaluation works for 180 days, and it needs internet in the first 10 to activate itself."
online-activation = true
```

- **There is no file with answers.** `editions` has those with which your exercises work, written as the ISO has them. The first one that the ISO of the learner has is installed. The word `Evaluation` is not needed: the complete one and the one to evaluate it are the same for the exercises. To see those that it has, open the ISO in Windows and run `Get-WindowsImage -ImagePath D:\sources\install.wim`, with its letter.
- **`language` is the one of the ISO**, because each language has its own.
- **The license is up to each learner.** The application asks for no key and does not activate anything. Link only to the official page, and do not upload the ISO anywhere.
- **Several editions are several images**, with the same ISO: one with desktop, another without it, another with the client.

A domain with two servers:

```toml
# labs/domain.toml
title = "A domain"

[[networks]]
id = "lan"
cidr = "10.30.0.0/24"

[[machines]]
id = "dc1"
image = "windows-server"
cpus = { minimum = 2, ideal = 4 }
memory-mib = { minimum = 2048, ideal = 4096 }
disk-gib = 64
interfaces = [{ network = "lan", address = "10.30.0.10" }]

[[machines]]
id = "files1"
image = "windows-server"
cpus = { minimum = 2, ideal = 2 }
memory-mib = { minimum = 2048, ideal = 4096 }
disk-gib = 64
interfaces = [{ network = "lan", address = "10.30.0.20" }]
```

```toml
# scenarios/domain.toml
title = "The domain of the office"
lab = "domain"

[[prepare]]
machine = "dc1"
timeout-seconds = 1800
restart = true
run = '''
$ErrorActionPreference = 'Stop'
Install-WindowsFeature AD-Domain-Services -IncludeManagementTools
$key = ConvertTo-SecureString 'Restore-2025' -AsPlainText -Force
Install-ADDSForest -DomainName office.test -SafeModeAdministratorPassword $key -NoRebootOnCompletion -Force
'''

# It answers before the domain is ready.
[[prepare]]
machine = "dc1"
timeout-seconds = 1200
run = '''
$ErrorActionPreference = 'Stop'
while ($true) { try { Get-ADDomain | Out-Null; break } catch { Start-Sleep 5 } }
while (-not (Resolve-DnsName _ldap._tcp.dc._msdcs.office.test -Type SRV -ErrorAction SilentlyContinue)) { Start-Sleep 5 }
$key = ConvertTo-SecureString 'Joining-2025' -AsPlainText -Force
New-ADUser joiner -AccountPassword $key -Enabled $true
'''

[[prepare]]
machine = "files1"
timeout-seconds = 1200
restart = true
run = '''
$ErrorActionPreference = 'Stop'
Set-DnsClientServerAddress -InterfaceAlias lan -ServerAddresses {{machine.dc1.address}}
$key = ConvertTo-SecureString 'Joining-2025' -AsPlainText -Force
$who = New-Object PSCredential 'joiner@office.test', $key
Add-Computer -DomainName office.test -Credential $who -Force
'''
```

```toml
# exercises/create-unit.toml
block = "accounts"
title = "Create an organizational unit"
scenario = "domain"
statement = "In the domain `office.test`, create the organizational unit `Sales`."

[[solve]]
machine = "dc1"
run = "New-ADOrganizationalUnit Sales"

[[objectives]]
id = "exists"
title = "The unit exists"
checks = [{ kind = "command", machine = "dc1", run = "[adsi]::Exists('LDAP://localhost/OU=Sales,DC=office,DC=test')", output-equals = "True", retry-seconds = 30 }]
```

- **`restart = true`** goes in the step that needs it. Do not restart in the command itself: the application would not know when it ends.
- **`$ErrorActionPreference = 'Stop'`** makes a step with several orders fail in the first one that does. Without it only the last one counts.
- **After creating a domain, wait until it answers**, as in the example. When the machine starts, commands such as `Get-ADUser` take more than a minute to work. In the checks, ask the directory itself with `[adsi]`, which answers before, and use `retry-seconds`.
- **The domain ends in `.test`.** The DNS of Windows Server 2025 does not admit a zone that ends in `.example`: the domain is created without it, no error is shown, and no machine can join it.
- **The user of the learner and the administrator have the same password in all the machines**, and the application shows it. When the domain is created, those of that machine become its users.
- **In a machine that belongs to the domain, the learner enters with the user of the machine.** With the desktop, or writing the user of the domain when connecting from a terminal, they enter with the other one.
- **Each adapter is named after its network**, as `lan`.
- **The desktop needs memory.** Try the lab with the minimum that you write, and count how much all the machines add up to.

### Network devices

```toml
# images/switch.toml
title = "Switch"
os = "other"
architecture = "x86-64"
credentials = { user = "admin", password = "admin" }

[shell]
prompt = '[>#] ?$'
begin = ["enable", "terminal length 0"]
error = '^%'

[[sources]]
kind = "learner"
id = "official-disk"
providers = ["hyper-v", "kvm", "proxmox"]
url = "https://vendor.example/downloads"
format = "qcow2"
instructions = "Sign in and download the disk for virtual machines."
```

`shell` explains how to talk with the device in its console: what appears when it waits for a command, what is written before anything else and what an error looks like. The steps and the checks are commands, as `run = "show vlan brief"`. **The application does not do labs with these images yet:** the format already admits them, so that they can be written.

### Mock exams on the same machines

```toml
# exams/one-server.toml
title = "One server"
duration-minutes = 60
pass = { score = 70, official = false }
shared-machines = true

[[sections]]
id = "practice"
title = "Practice"
exercises = ["create-user", "share-folder"]
```

Without `shared-machines`, each exercise has its own starting point, and a mistake in one does not affect the others. With that key, those of the same scenario happen at once in the same machines, as in the exams that have a single environment.

### Which version to declare

`standard` says which version of the format you use. New applications read the earlier certifications, so there is no need to change it without a reason. The reference says since which version each key exists, and the validator warns if you use one that is newer than the declared one.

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
