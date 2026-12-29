# Author guide

[Español](guide.es.md)

How to create a certification: a complete course with theory, questions, practice and mock exams. You do not need to program. You write text files, and the validator says what is wrong and on which line.

## Start

1. Download the [validator](../README.md#validator). Then open a terminal in the folder where you are going to work.
2. Create a catalog, which is the folder of your certifications, and a certification inside. The name of its folder is its id, in lower case and with hyphens:

   ```sh
   validator catalog my-catalog
   cd my-catalog
   validator new certifications/my-certification --example
   ```

   `--example` creates it with a small example of everything: theory, questions, two exercises with their lab, a mock exam and a translation. Without that option it is almost empty.

3. Change the texts of `catalog.toml` and the files of the certification, with any text editor. If you do not want the translation, delete `translations/`.
4. Check it all as often as you want, and correct what it says. Without errors, it also brings up to date `index.json`, the list of what the catalog has:

   ```sh
   validator index .
   ```

## Try it in the application

1. In **Catalog**, choose **Link a catalog** and write the path of the folder `my-catalog`.
2. Install the certification. From then on, what you save in the folder is seen in the application after a couple of seconds, without changing `version` or writing the index. If there is a mistake, the page says it, with its file and its line, and you still see the last version that was right.
3. In each exercise, choose **Try the solution**. The application prepares it, checks it, runs its `solve` steps and checks it again. It has to fail at the beginning, and everything has to be achieved at the end.
4. Do the exercises as a learner too, following your own written solution.

To try all the exercises in a row, for example before publishing, use the application from a terminal:

```sh
platform --test my-catalog
platform --test my-catalog --only my-certification/create-user
```

It says how each one went and ends with an error if any of them fails, so it is also of use in a continuous integration service that has virtual machines. It does not touch what you have in the application. In the PowerShell of Windows, add `| Out-Host` to see what it says. What `procedure` looks at cannot be tried like this, because it depends on the programs that a person uses.

## Create it with an AI

This command puts the guide, the format, the reference and the complete example in a single file:

```sh
validator guide > complete-guide.md
```

Give it to the AI with your request and these rules:

> Follow only this document. Do not invent keys. Write original questions: never real exam questions, not even from memory. If you do not know a fact, a download address or a checksum, say so instead of inventing it. Give each file with its full path.

Then run `validator index .` in the folder of the catalog, and give it the errors until there are none. The validator checks the form, not the content: **have someone who knows the subject review the answers, and try each exercise**.

## Order of work

1. **Blocks**, in `certification.toml`: the topics. If the exam publishes its objectives, copy them in [`syllabus`](#the-syllabus).
2. **Theory**, in `lessons/`: a `.toml` with the block and title, and a `.md` with the text.
3. **Questions**, in `questions/`.
4. **Practice**: first the image, then the lab, the variables, the scenario and the exercises. Before writing them, draw the [states that link them](#practices-that-change-each-time).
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
| Managing a cloud from a machine, or joining both | A lab with [machines and a cloud](#machines-and-a-cloud-at-once) |
| A system with a license | A [`learner`](#systems-that-the-learner-provides) source |
| Windows machines, or a domain | An image with [`editions`](#windows), and `restart = true` in the steps that need it |
| Something that takes long to prepare, as a cluster | A lab with [`keep-prepared`](#a-lab-that-takes-long-to-prepare) |
| A key or a license of the learner | [`learner-data`](#data-that-the-learner-provides) in the lab |
| A network device | An image with [`shell`](#network-devices) |
| Cisco devices | An image of a [simulator](#cisco-devices) |
| Practices, mock exams and tests that change each time | [States](#practices-that-change-each-time) that link the exercises, and `draw` |
| Several tasks on the same machines | A mock exam with [`shared-machines`](#mock-exams-on-the-same-machines) |
| Knowing which tool was used | The check `procedure`, or `tool-limits` to forbid it |
| That it still works after a restart | `reboot = true` in the exercise |
| Investigating the machines and answering with what is found | [`accepted`](#answering-with-what-is-found) in the objective |
| Automating something, as with Ansible or a script | An exercise that is checked in [clean machines](#checking-in-clean-machines) |
| Seeing the page of a server or a panel in the browser | [`pages`](#pages-of-a-machine) in the machine |
| Parts with their own time, rests or a minimum in each one | A [mock exam by parts](#mock-exams-by-parts) |
| A case with several questions that go together | `together = true` in the set of questions |
| Calculations, half written commands or pointing at a drawing | The [kinds of question](#kinds-of-question) `number`, `gaps` and `hotspot` |
| A machine that does not start, or whose `root` password nobody knows | `console = ["server"]` in the exercise, and break it in `prepare` |
| Installing other machines by the network (PXE) | A machine with [`empty = true`](#an-empty-machine-that-is-installed-by-the-network) |
| Reading documentation in the exam | Texts in `reference/`, which the learner opens during the mock exam |

### The account of the learner in a cloud

```toml
# labs/account.toml
title = "Your account"

[cloud]
service = "aws"
permissions = ["Create and delete networks and their parts, in one region"]
resources = ["AWS::EC2::Subnet", "AWS::EC2::VPC"]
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
- `resources` are the types that the learner can make, with the name that [CloudFormation](https://docs.aws.amazon.com/AWSCloudFormation/latest/TemplateReference/aws-template-resource-type-ref.html) gives them. Write only the ones that are needed: they are also the permissions. The application refuses those that manage keys or permissions, as `AWS::IAM::Role`, and those that cannot exist without a role, as `AWS::Lambda::Function`, because the key of the lab cannot give one. Also `AWS::SSM::Association` and `AWS::SSM::MaintenanceWindowTask`, which run commands in machines that the learner already had. With a type that can have a role, as `AWS::EC2::Instance`, the lab is not opened if the learner already has something of that type with one, or if AWS does not say whether it has it, as with `AWS::EC2::LaunchTemplate`.
- **It can cost money to the learner.** Choose free resources whenever you can, and say it in the statement when they are not.
- The application only does these labs with `aws`.

### Machines and a cloud at once

```toml
# labs/bridge.toml
title = "An office with a part in the cloud"

[cloud]
service = "aws"
permissions = ["Create and delete networks and their parts, in one region"]
resources = ["AWS::EC2::Subnet", "AWS::EC2::VPC"]

[[networks]]
id = "office"
cidr = "10.50.0.0/24"
internet = true

[[machines]]
id = "desk"
image = "debian"
cpus = { minimum = 1, ideal = 2 }
memory-mib = { minimum = 512, ideal = 1024 }
disk-gib = 8
interfaces = [{ network = "office" }]
```

```toml
# scenarios/bridge.toml
title = "Office and cloud"
lab = "bridge"

[[prepare]]
resource = "AWS::EC2::VPC"
id = "remote"
name = "remote"
properties = { CidrBlock = "10.60.0.0/16" }

# It goes later, so it already knows what the network is called.
[[prepare]]
run = "echo 'network = {{resource.remote}}' > /etc/remote.conf"
```

```toml
# exercises/extend-office.toml
block = "accounts"
title = "Extend the office"
scenario = "bridge"
statement = "In the network that `/etc/remote.conf` says, create the part `desks`, with the range `10.60.30.0/24`. Write that range in `/etc/remote-range`."

[[objectives]]
id = "desks"
title = "The part exists"
checks = [{ kind = "cloud-resource", resource = "AWS::EC2::Subnet", name = "desks", properties = { CidrBlock = "10.60.30.0/24" } }]

[[objectives]]
id = "range"
title = "The office knows it"
checks = [{ kind = "file", path = "/etc/remote-range", contains = "10.60.30.0/24" }]
```

- The machines are made in the computer of the learner, in their server or in a cloud, as those of any lab.
- **The key of the account does not reach the machines.** If one needs it, the learner copies it from the application and pastes it there. It lasts for an hour. Install in `prepare` the tool that they are going to use.
- **Beginning an exercise again empties the account and prepares everything again.** What takes long to install goes in `prepare` of the lab, without any `resource`: that way it is only done once.
- They cannot be used in a mock exam yet.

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
- **`language` is the one of the ISO**, because each language has its own. Each one names its editions in its own way: the Spanish one says `(experiencia de escritorio)`.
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
- **`as-learner` goes on working if the learner changes their password**, but then it does not reach the shared folders of other machines nor what Windows encrypts for that user. Do not ask for both things in the same exercise.
- **Each adapter is named after its network**, as `lan`.
- **The desktop needs memory.** Try the lab with the minimum that you write, and count how much all the machines add up to.

### A lab that takes long to prepare

```toml
# labs/cluster.toml
title = "Cluster of two machines"
keep-prepared = true

[[networks]]
id = "inside"
cidr = "10.40.0.0/24"
internet = true

[[machines]]
id = "first"
image = "debian"
cpus = { minimum = 1, ideal = 2 }
memory-mib = { minimum = 1024, ideal = 2048 }
disk-gib = 10
interfaces = [{ network = "inside" }]

[[machines]]
id = "second"
image = "debian"
cpus = { minimum = 1, ideal = 2 }
memory-mib = { minimum = 1024, ideal = 2048 }
disk-gib = 10
interfaces = [{ network = "inside" }]

[[prepare]]
machine = "first"
run = "apt-get update && apt-get install --yes cluster-tool && cluster-tool create"
timeout-seconds = 1800

[[prepare]]
machine = "second"
run = "apt-get update && apt-get install --yes cluster-tool && cluster-tool join {{machine.first.address}}"
timeout-seconds = 900
```

The application goes through these steps the first time, turns the machines off and keeps them. The next labs begin from there, and in seconds or a few minutes they are ready for the `prepare` of the scenario.

- **Everything has to come back by itself after a restart**: enable the services, and do not leave anything only in memory or in `/tmp`.
- **What changes each time goes in the scenario.** The variables of the lab keep the value of the first time.
- **Wait for the end of what the steps begin**, as with `kubectl wait`: when the last one ends, the machines are turned off.
- **It takes disk**: a copy of the disk of each machine, which the learner can delete in Settings.
- **Not with Windows**: a lab with a machine that has it is prepared each time.
- Changing the lab, its images, `scripts/` or `files/` prepares it again.

### Data that the learner provides

For what only the learner has, as the key of a subscription or a license:

```toml
# certification.toml, at the end
[[learner-data]]
id = "activation-key"
title = "Activation key"
instructions = "Sign in with your account and create a key. It is for installing the packages of the exercises."
url = "https://vendor.example/keys"
```

```toml
# labs/registered.toml
title = "Registered server"
learner-data = ["activation-key"]

[[networks]]
id = "inside"
cidr = "10.40.0.0/24"
internet = true

[[machines]]
id = "server"
image = "debian"
cpus = { minimum = 1, ideal = 2 }
memory-mib = { minimum = 1024, ideal = 2048 }
disk-gib = 8
interfaces = [{ network = "inside" }]

[[prepare]]
run = 'registration-tool --key "$LEARNER_ACTIVATION_KEY"'
timeout-seconds = 300

[[release]]
run = "registration-tool --remove"
```

- The application asks for it once, before making the first lab that needs it, and keeps it in the key store of the system. It does not appear in the record, in the copies or in the certification.
- **It reaches the steps `run` and `script` as an environment variable**: `LEARNER_` and its `id`, in capital letters and with `_`. It cannot go in the texts, in the files or in the checks.
- **`release` gives back what the machine has outside**, and runs before it is deleted. Without it, each deleted lab would still count in the account of the learner. It has ten minutes in all, whatever its steps ask for, and then the lab is deleted in any case.
- **With `keep-prepared`**, remove the registration at the end of `prepare` and do it in the scenario: what is kept is copied to each lab. When the learner changes or deletes the data, what was kept with it is deleted.
- `secret = false` shows it when it is written, for what does not have to be hidden, and `pattern` tells when it does not have the right form.
- Only ask for what is essential: the learner sees which certification asks for it and what for.

### An empty machine that is installed by the network

```toml
# labs/rollout.toml
title = "A server and an empty machine"

[[networks]]
id = "rack"
cidr = "10.70.0.0/24"
internet = true

[[machines]]
id = "server"
image = "debian"
cpus = { minimum = 1, ideal = 2 }
memory-mib = { minimum = 1024, ideal = 2048 }
disk-gib = 12
interfaces = [{ network = "rack" }]

[[machines]]
id = "blank"
empty = true
cpus = { minimum = 1, ideal = 2 }
memory-mib = { minimum = 2048, ideal = 2048 }
disk-gib = 10
interfaces = [{ network = "rack", address = "10.70.0.20" }]
```

```toml
# scenarios/rollout.toml
title = "A new machine"
lab = "rollout"

# What is not asked for is already done.
[[prepare]]
run = "apt-get update && apt-get install --yes dnsmasq && systemctl stop dnsmasq"
timeout-seconds = 300
```

```toml
# exercises/install-by-network.toml
block = "accounts"
title = "Install a machine by the network"
scenario = "rollout"
minutes = 60
statement = """
Prepare `server` so that `blank`, whose card is `{{machine.blank.mac}}`, installs itself by the network.
It has to end with the address `{{machine.blank.address}}` and accept SSH.
Turn it on when the server is ready, and grade when it has ended."""

[[objectives]]
id = "reserved"
title = "Its address is reserved"
checks = [{ kind = "command", run = "grep -rqi '{{machine.blank.mac}}.*{{machine.blank.address}}' /etc/dnsmasq.conf /etc/dnsmasq.d" }]

[[objectives]]
id = "installed"
title = "It is installed and accepts SSH"
checks = [{ kind = "port", machine = "blank", from = "server", port = 22, retry-seconds = 120 }]
```

- **It starts from its disk and, while that has nothing, from its networks.** It uses UEFI, without Secure Boot. The learner turns it off and on from the application.
- **The application cannot enter in it**, before or after. It is checked from another machine: with `port` and `from`, or with a `command` that asks it something, for example by SSH.
- Nobody gives it its `address`: it is the one that the server of the learner has to give it.
- **It has no internet**, even if its network does. The packages have to come from the server or go through it.
- It receives the memory of `minimum`. Installers often ask for 2 GiB or more.
- In Hyper-V its screen can be seen. In the other environments there is only a text console: ask in the statement for the start to have `console=ttyS0`.
- It works in Hyper-V, KVM and Proxmox, not in containers nor in a cloud.

### Network devices

```toml
# images/switch.toml
title = "Switch"
os = "other"
architecture = "x86-64"
credentials = { user = "admin", password = "admin" }

[shell]
prompt = '[>#] ?$'
begin = ["disable", "enable", "undebug all", "terminal length 0"]
error = '^% '
save = ["write memory"]

[[sources]]
kind = "learner"
id = "official-disk"
providers = ["hyper-v", "kvm", "proxmox"]
url = "https://vendor.example/downloads"
format = "qcow2"
instructions = "Sign in and download the disk for virtual machines."
```

`shell` explains how to talk with the device in its console: what appears when it waits for a command, what is written before anything else and what an error looks like. `begin` should start by giving up the permissions, as `disable` does: this way it is known at once whether the learner has set a password that the application does not know. Then turn off what the device can be writing by itself, as `undebug all` does, because it gets mixed with the answers. Do not do it with a command that stays in the configuration, such as `no logging console`. `notice` is for what looks like one and only warns of something. The steps and the checks are commands, as `run = "show vlan brief"`. `save` keeps the configuration before the device is turned off.

Some devices do not have what UEFI needs to start, such as the CHR of MikroTik. Then their image also has `firmware = "bios"`. If you do not know, try the disk: without the right one, the console says nothing.

If an exercise makes the learner change a password of the device, write it in the exercise. Without it, the application could not enter to check:

```toml
credentials = [{ machine = "switch", user = "admin", password = "{{var.password}}" }]
```

### Cisco devices

The license of Cisco only lets its images run inside Cisco Modeling Labs (CML), whose free edition turns on 5 devices at once and 5 more computers. The learner has it, and the application makes the lab in it:

```toml
# images/router.toml
title = "Cisco router"
os = "other"
architecture = "x86-64"

[shell]
prompt = '^[\w.-]+(\([\w./-]+\))?[>#] ?$'
begin = ["disable", "enable", "undebug all", "terminal length 0"]
error = '^%( |[A-Z][a-z])'
notice = '^% ?(Use |Warning|Generating |Applying |Access VLAN does not exist|Only classful)'
answers = [{ when = '\[yes/no\]: ?$', write = "no" }]
save = ["write memory"]
configuration = "show running-config"
saved-configuration = "show startup-config"

[[sources]]
kind = "simulator"
service = "cml"
node = "iol-xe"
```

- `node` is `iol-xe` for a router and `ioll2-xe` for a switch. Every other device of CML has its own name, in its list of node definitions.
- All the machines of the lab have to be in CML. A computer can be `alpine`, with its own `shell`.
- To go back, only what `configuration` writes is kept. Put `vtp mode transparent` in the `prepare` of each switch, so that its VLANs are there.
- Use a network with `kind = "link"` between two devices: it is a cable, as in a real rack, so it joins two and no more.
- The names of the cards are those of the device: the first one of `iol-xe` is `Ethernet0/0`.
- Nobody records what is written in a device. Check what it has with `command`, because there is no `procedure` for it, nor `tool-limits` if the lab only has devices.

### Practices that change each time

So that the learner understands instead of memorizing, write a battery of exercises for each block and let the application draw some of them. They are not linked by naming each other but by **states**: what each one leaves (`gives`), needs (`requires`) and destroys (`undoes`). Any exercise that leaves `user` can go before any one that needs `user`.

```toml
# scenarios/ladder.toml
title = "A ladder of accounts"
lab = "server"
variables = ["people", "guests"]
draw = { accounts = 3 }
```

```toml
# variables/guests.toml
[guest]
kind = "choice"
values = ["eva", "hugo", "noa"]
```

```toml
# exercises/add-account.toml
block = "accounts"
title = "Create a user"
scenario = "ladder"
gives = ["user"]
level = "easy"
minutes = 3
statement = "Create the user `{{var.user}}`, with a home folder."

[[solve]]
run = "useradd -m {{var.user}}"

[[objectives]]
id = "exists"
title = "The user {{var.user}} exists"
checks = [{ kind = "user", name = "{{var.user}}" }]
```

```toml
# exercises/add-numbered-account.toml
block = "accounts"
title = "Create a user with a number"
scenario = "ladder"
gives = ["user"]
minutes = 4
statement = "Create the user `{{var.user}}`, with a home folder and the UID 1500."

[[solve]]
run = "useradd -m -u 1500 {{var.user}}"

[[objectives]]
id = "number"
title = "The user {{var.user}} has the UID 1500"
checks = [{ kind = "user", name = "{{var.user}}", uid = 1500 }]
```

```toml
# exercises/allow-sudo.toml
block = "accounts"
title = "Let the user be administrator"
scenario = "ladder"
requires = ["user"]
gives = ["administrator"]
minutes = 3
statement = "Let `{{var.user}}` use `sudo`, through the group of the system for it."

[[solve]]
run = "usermod -aG sudo {{var.user}}"

[[objectives]]
id = "in-group"
title = "{{var.user}} belongs to the group sudo"
checks = [{ kind = "user", name = "{{var.user}}", groups = ["sudo"] }]
```

```toml
# exercises/forbid-sudo.toml
block = "accounts"
title = "Take the permission away"
scenario = "ladder"
requires = ["administrator"]
undoes = ["administrator"]
minutes = 3
statement = "`{{var.user}}` must stop being administrator, but keep the account."

[[solve]]
run = "gpasswd -d {{var.user}} sudo"

[[objectives]]
id = "out-of-group"
title = "{{var.user}} is not in the group sudo"
checks = [{ kind = "command", run = "id -nG {{var.user}} | grep -qw sudo", exit-code = 1 }]
```

```toml
# exercises/forbid-and-delete.toml
block = "accounts"
title = "Take the permission away and delete a guest"
scenario = "ladder"
requires = ["administrator"]
undoes = ["administrator"]
level = "hard"
minutes = 5
statement = "`{{var.user}}` must stop being administrator. Also delete the user `{{var.guest}}`, with their home folder."

[[prepare]]
run = "id {{var.guest}} || useradd -m {{var.guest}}"

[[solve]]
run = "gpasswd -d {{var.user}} sudo && userdel -r {{var.guest}}"

[[objectives]]
id = "out-of-group"
title = "{{var.user}} is not in the group sudo"
checks = [{ kind = "command", run = "id -nG {{var.user}} | grep -qw sudo", exit-code = 1 }]

[[objectives]]
id = "deleted"
title = "The user {{var.guest}} does not exist"
checks = [{ kind = "user", name = "{{var.guest}}", exists = false }]
```

`draw = { accounts = 3 }` takes three exercises of the block `accounts` each time. Here there are four practices: one of the two that create the user, the one that gives the permission, and one of the two that take it away. The values of the variables also change.

- **Give the same state in several exercises.** They are ways of taking the same step, so only one of them comes out. This is what multiplies the practices: with three ways in each of four steps there are 81.
- **Each state is a promise.** Everyone who gives it leaves the same: the same user, the same path. An exercise has to work after any of those that give what it needs, and has to undo what any of them did. If one gives the permission with the group and another one with a file, whoever takes it away has to look at both. If they do not leave the same, they are two different states.
- **What only one exercise uses goes in its `prepare`**, as the guest of the last one. If another exercise also creates it, make it a state and give it there.
- **Write the statement so that it can be understood on its own**, without speaking of the previous exercise: it is not always the same one.
- **Write `solve` in all of them.** If the learner fails or skips one, the application leaves it solved before the next one.
- **Write twice as many exercises as you draw, or more.** The validator warns when the draw is always the same (`same-practice`) and when an exercise can never come out (`never-drawn`).
- **Say the `minutes` and the `level`** (`easy`, `medium` or `hard`) of each one. The mock exams use them to be as hard each time.

`platform --test` tries each exercise after each one that can go before it, so it finds those that only work after one of them.

A mock exam can also draw its tasks, as many as the real one has of each block:

```toml
# exams/drawn.toml
title = "Different each time"
duration-minutes = 20
pass = { score = 70, official = false }

[[sections]]
id = "practice"
title = "Practice"
exercises = ["add-account", "add-numbered-account", "allow-sudo", "forbid-sudo", "forbid-and-delete"]
draw = { accounts = 2 }
```

Each task begins with what it requires already solved, so a mistake in one does not count twice. With [`shared-machines`](#mock-exams-on-the-same-machines), two tasks that depend on each other never come out together, so write several ladders in each block that do not need each other.

In the tests it is `count`: with `count = 10` in a set of questions, each attempt asks ten of them, first those that have been asked fewer times. Write three or four questions for each point of the syllabus, that ask about it in different ways.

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

### Mock exams by parts

```toml
# exams/watch.toml
title = "A whole watch"
duration-minutes = 40
pass = { score = 60, official = false }
navigation = "by-section"

[[sections]]
id = "theory"
title = "Before going up"
questions = ["basics", "lamp"]
quotas = { basics = 2 }
minimum = 50
duration-minutes = 15
break-minutes = 5
allowed-material = []

[[sections]]
id = "practice"
title = "In the tower"
exercises = ["automate-web"]
```

`duration-minutes` is the time of that part, inside the whole. `break-minutes` is the rest that can be taken after it, with the clocks stopped. `minimum` is the percentage without which the exam is not passed, even if the total score is enough. `quotas` says how many questions come from each set.

### Checking in clean machines

```toml
# labs/site.toml
title = "Two web servers"

[[networks]]
id = "office"
cidr = "10.0.0.0/24"

[[machines]]
id = "control"
image = "debian"
interfaces = [{ network = "office", address = "10.0.0.10" }]
cpus = { minimum = 1, ideal = 1 }
memory-mib = { minimum = 512, ideal = 1024 }
disk-gib = 8

[[machines]]
id = "web1"
image = "debian"
interfaces = [{ network = "office", address = "10.0.0.11" }]
cpus = { minimum = 1, ideal = 1 }
memory-mib = { minimum = 512, ideal = 1024 }
disk-gib = 8

[[machines]]
id = "web2"
image = "debian"
interfaces = [{ network = "office", address = "10.0.0.12" }]
cpus = { minimum = 1, ideal = 1 }
memory-mib = { minimum = 512, ideal = 1024 }
disk-gib = 8
```

```toml
# scenarios/site.toml
title = "Two web servers"
lab = "site"
```

```toml
# exercises/automate-web.toml
block = "files"
title = "Automate the web servers"
scenario = "site"
statement = "Write `~/site.yml` in `control`. It has to leave `web1` and `web2` with the web service running."
clean = ["web1", "web2"]

[[apply]]
machine = "control"
as-learner = true
run = "ansible-playbook ~/site.yml"
timeout-seconds = 600

[[objectives]]
id = "running"
title = "The service is running in both machines"
checks = [
  { kind = "service", machine = "web1", name = "nginx", running = true },
  { kind = "service", machine = "web2", name = "nginx", running = true },
]
```

When it is checked, `web1` and `web2` go back to how the exercise gave them, the steps of `apply` run and the result is checked. So it is known that the automation does it, and not that the learner did it by hand. Then the learner gets everything back as they left it. In a container or in a cloud, only `web1` and `web2` go back, and what `apply` does in the others stays. What the learner writes has to be in a machine that is not in `clean`. The `prepare` steps of the scenario leave first what the automation needs: here, Ansible in `control` and its SSH key in the other two.

### Answering with what is found

```toml
# variables/traces.toml
[intruder]
kind = "choice"
values = ["192.0.2.14", "192.0.2.77", "198.51.100.9"]
```

```toml
# exercises/find-intruder.toml
block = "files"
title = "Find the intruder"
scenario = "office"
variables = ["traces"]
statement = "Someone has tried many times to enter as `root`. The attempts are in `/var/log/gate.log`."

[[prepare]]
run = """
for number in $(seq 9); do echo "refused olga 192.0.2.$number"; done > /var/log/gate.log
for number in $(seq 40); do echo "refused root {{var.intruder}}"; done >> /var/log/gate.log
"""

[[objectives]]
id = "address"
title = "Address of the intruder"
accepted = ["{{var.intruder}}"]
```

The learner writes the answer next to the objective. An objective can also have `checks`, for what has to be found out and then fixed. Say in the title what has to be written and how, and put in `accepted` every right way of writing it.

### Pages of a machine

In the lab:

```toml
[[machines]]
id = "control"
pages = [{ id = "panel", title = "The panel", port = 8080 }]
```

The application shows a button that opens that page in the browser of the learner, without giving internet to the lab or opening its network. With `scheme = "https"`, the browser warns if it does not know the certificate.

### The syllabus

In `certification.toml`:

```toml
report = "https://github.com/my-account/my-catalog/issues"

[[syllabus]]
id = "permissions"
block = "accounts"
number = "1.2"
title = "Manage the permissions of the files"
```

Then each lesson, set of questions or exercise says which points it works on: `covers = ["permissions"]`. The validator warns about the points that nothing covers, and the learner sees how far they are in each one and how they did in the mock exam. `report` is the page where they can tell a mistake.

### Kinds of question

```toml
# questions/lamp.toml
block = "files"
title = "The lamp"

[[questions]]
id = "turns"
kind = "number"
text = "How many times does it turn in a minute?"
value = 15
tolerance = 0.5
unit = "turns"

[[questions]]
id = "order"
kind = "gaps"
text = "Complete the command: `systemctl {{gap.action}} --now {{gap.service}}`"
gaps = [
  { id = "action", accepted = ["enable"], decoys = ["start", "reload"] },
  { id = "service", accepted = ["lamp", "lamp.service"] },
]

[[questions]]
id = "who"
kind = "hotspot"
text = "Which machine turns the lamp?"
image = "assets/plan.svg"
answers = ["beacon"]
areas = [
  { id = "control", title = "Machine on the left", x = 7, y = 28, width = 26, height = 44 },
  { id = "beacon", title = "Machine on the right", x = 67, y = 28, width = 26, height = 44 },
]

[[questions]]
id = "best"
kind = "single"
text = "What is the best way to leave it ready?"
answer = "script"
options = [
  { id = "script", text = "With a script", explanation = "It always gives the same result." },
  { id = "notes", text = "By hand, with a list", explanation = "It works, but it depends on whoever follows it.", credit = 0.5 },
]
```

A gap with `decoys` is chosen from a list, and without them it is written. The measures of an area are percentages of the image. `credit` gives part of the points to an option that works but is not the best. The other kinds are `multiple`, `order`, `match` and `text`.

To choose some actions among several and also sort them, use `match`, with the steps on the left and what is left over in `decoys`:

```toml
# questions/steps.toml
block = "files"
title = "The start of the lamp"

[[questions]]
id = "steps"
kind = "match"
text = "Choose the three actions that leave the lamp turning, in order."
decoys = ["Restart the computer"]
pairs = [
  { id = "first", left = "Step 1", right = "Copy the file of the service" },
  { id = "second", left = "Step 2", right = "Read the services again" },
  { id = "third", left = "Step 3", right = "Turn on the service" },
]
```

`penalty` is the part of the points that a wrong answer takes away. If the real exam has one, write it in the exam and not in the questions, because the same ones can be in others: `penalty = 0.25` takes away a right answer for every four wrong ones. A blank one never takes anything away.

### What a lesson can have

```markdown
![The lamp turning at night](assets/lamp.webm "assets/lamp.vtt")

> [!WARNING]
> What is only done by hand is lost with the machine.

Download the [table of signatures](files/signatures.txt) and do the [exercise](exercises/create-user.toml).
```

- Images, videos and sounds go in `assets/`, and are written in the same way. The subtitles go between quotes, and between brackets, what is said to whoever does not see them.
- The notices are `NOTE`, `TIP`, `IMPORTANT`, `WARNING` and `CAUTION`.
- A link to `files/` is downloaded, and one to another lesson, some questions, an exercise or a mock exam leads to it. To go to a part of a lesson, add its heading: `lessons/accounts.md#user-groups`.
- A file of `assets/` or `files/` can have its translation, in `translations/<language>/` and with the same path.

### Which version to declare

`standard` says which version of the format you use. Today there is only `1.0`. New applications will read the earlier certifications, so there will be no need to change it without a reason. The reference will say since which version each new key exists, and the validator will warn if you use one that is newer than the declared one.

## Advice

- **Check the result, not the method.** Use `procedure` only if the real exam requires a specific tool. It is not for an exercise about the audit of the system, such as `auditd`, `auditpol` or clearing its logs: that is what the application looks at to know which programs have been used.
- **One objective, one idea.** The learner sees which ones failed. With `advice` you also tell them what to review when it fails.
- **Keep your notes in the certification itself**, with keys that start with `x-`, such as `x-reviewed = "2027-01-15"`. The application does not look at them.
- **Link the exercises** with `requires` when one starts where another ends. If one deletes what others need, declare it with `undoes`. To have [different practices](#practices-that-change-each-time), link them by states.
- **Say the minimum you have tested.** Below it, the application does not start the lab.
- **Do not count on the name of an extra disk.** It can be `sda` in one start and `sdb` in the next. Look for the one without partitions, or by its size, and mount it by its UUID.
- **Use downloads of one exact version**, never the address of the latest one. Its content changes and the checksum would stop matching.
- **Copy the checksum** that the maker of the system publishes. SHA-256 and SHA-512 are accepted.
- **Write where the exam data comes from**, in `sources`, with the date. If the pass mark is not published, use `official = false`.
- **Raise `version`** each time you publish, tell the changes in `CHANGELOG.md`, and `revision` in an item that now asks for something different.

## Translate it

Repeat the path of the file inside `translations/<language>/` and write only the texts. What is missing is shown in the original language. `validator check` says how many are left. The name of an image is not counted, because it is usually the same: translate it only if it says more than the system, such as `Debian 13 without a network`.

## Publish it

1. Run `validator index .` each time something changes.
2. Upload the catalog to a public repository, for example on GitHub, with all its files, also `.gitattributes`: it makes them the same on every system, so that they match the index.
3. Learners link the address of your repository in **Catalog**.

## What you cannot include

- Real exam questions, even rewritten from memory. Exam agreements usually forbid it.
- Systems or programs whose license forbids sharing them. Use a `learner` source, as [Systems that the learner provides](#systems-that-the-learner-provides) explains.
- Private passwords or keys. Everything in a certification is public.
