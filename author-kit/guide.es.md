# Guía del autor

[English](guide.md)

Cómo crear una certificación: un curso completo con teoría, preguntas, práctica y simulacros. No hace falta programar. Escribes archivos de texto, y el validador dice qué está mal y en qué línea.

## Empezar

1. Instala el [validador](../README.es.md#validador), con una sola orden. Después abre una terminal en la carpeta en la que vayas a trabajar.
2. Crea un catálogo, que es la carpeta de tus certificaciones, y dentro una certificación. El nombre de su carpeta es su id, en minúsculas y con guiones:

   ```sh
   validator catalog mi-catalogo
   cd mi-catalogo
   validator new certifications/mi-certificacion --example
   ```

   `--example` la crea con un ejemplo pequeño de todo: teoría, preguntas, dos ejercicios con su laboratorio, un simulacro y una traducción. Sin esa opción está casi vacía.

3. Cambia los textos de `catalog.toml` y los archivos de la certificación, con cualquier editor de texto. Con `language = "es"` la escribes en español, y entonces sobra `translations/es/`.
4. Compruébalo todo cuando quieras, y corrige lo que diga:

   ```sh
   validator check . --language es
   ```

## Probarla en la aplicación

1. Genera el índice, que es lo que lee la aplicación:

   ```sh
   validator index .
   ```

2. En **Catálogo**, elige **Vincular un catálogo** y escribe la ruta de la carpeta `mi-catalogo`.
3. Instala la certificación y haz cada ejercicio como un alumno. Corrígelo antes de resolverlo, para ver que falla, y otra vez después.

Cuando cambies algo, sube `version` en `certification.toml`, genera el índice otra vez y elige **Buscar novedades** en **Catálogo**.

## Crearla con una IA

Esta orden reúne en un solo archivo la guía, el formato, la referencia y el ejemplo completo:

```sh
validator guide --language es > guia-completa.md
```

Dáselo a la IA con tu petición y con estas reglas:

> Sigue solo este documento. No inventes claves. Escribe preguntas originales: nunca preguntas reales de examen, ni siquiera de memoria. Si no conoces un dato, una dirección de descarga o una huella, dilo en vez de inventarlo. Entrega cada archivo con su ruta completa.

Después ejecuta `validator check` y pásale los errores hasta que no quede ninguno. El validador revisa la forma, no el contenido: **alguien que conozca el tema debe revisar las respuestas y probar cada ejercicio**.

## Orden de trabajo

1. **Bloques**, en `certification.toml`: los temas.
2. **Teoría**, en `lessons/`: un `.toml` con el bloque y el título, y un `.md` con el texto.
3. **Preguntas**, en `questions/`.
4. **Práctica**: primero la imagen y después el laboratorio, las variables, el escenario y los ejercicios.
5. **Simulacros**, en `exams/`: reutilizan las preguntas y los ejercicios que ya tienes.

Cada parte es opcional. Una certificación que solo tiene preguntas es válida, y la aplicación solo muestra lo que hay.

## Cómo encajan las piezas de un ejercicio

El [ejemplo](example) las tiene todas. Las cuatro primeras se escriben una vez y sirven para todos los ejercicios:

| Archivo | Qué dice |
| --- | --- |
| [`images/debian.toml`](example/images/debian.toml) | Qué sistema usar, de dónde se descarga y en qué entornos funciona |
| [`labs/server.toml`](example/labs/server.toml) | Qué máquinas y redes hacen falta |
| [`variables/people.toml`](example/variables/people.toml) | Qué cambia cada vez |
| [`scenarios/office.toml`](example/scenarios/office.toml) | Une el laboratorio y las variables, y prepara el punto de partida |
| [`exercises/create-user.toml`](example/exercises/create-user.toml) | El enunciado, las pistas, la solución y los objetivos que se comprueban |

En un ejercicio, `prepare` es lo que debe existir antes de empezar, y `solve` es cómo lo resuelve la aplicación si el alumno se lo salta y otro ejercicio lo necesita. Cada objetivo tiene sus comprobaciones, y las que se repiten van en `checks/`, como [`private-folder.toml`](example/checks/private-folder.toml).

## Sistemas que aporta el alumno

Cuando un sistema no se puede compartir, el alumno lo descarga con su cuenta y elige el archivo en la aplicación. La imagen lleva una fuente `learner`:

```toml
[[sources]]
kind = "learner"
id = "official-disk"
providers = ["hyper-v", "kvm", "proxmox"]
url = "https://vendor.example/downloads"
format = "qcow2"
instructions = "Entra con tu cuenta y descarga el disco para máquinas virtuales, no el instalador."
admitted = [
  { name = "system-10.1-x86_64-kvm.qcow2", checksum = "sha256:…" },
]
```

- **Pide el disco mejor que la ISO.** Una ISO es el instalador, y hay que [instalarla antes](#instalar-el-sistema-desde-su-iso). El disco (`.qcow2`, `.vhdx`, `.vhd` o `.raw`) ya tiene el sistema instalado. Los fabricantes suelen publicarlo para máquinas virtuales o para la nube, con cloud-init.
- **`admitted` es opcional.** Con esa lista, la aplicación calcula el SHA-256 del archivo y solo admite los que estén en ella. Añade una línea por cada archivo que hayas probado, y otra cuando el fabricante publique uno nuevo. Sin la lista, se admite cualquier disco.
- **Copia la huella de la página oficial**, y comprueba que es la del disco y no la de la ISO.

### Instalar el sistema desde su ISO

Esto es para Linux; [Windows](#windows) no necesita ningún archivo. Si el fabricante solo da el instalador, o si quieres decidir cómo queda instalado el sistema (particiones, LVM, paquetes, SELinux…), usa `format = "iso"` y pon las respuestas del instalador en un archivo de la certificación. La aplicación lo instala sola una vez y guarda el disco, que sirve para todos los laboratorios.

```toml
[[sources]]
kind = "learner"
id = "official-installer"
providers = ["hyper-v", "kvm", "proxmox"]
url = "https://vendor.example/downloads"
format = "iso"
instructions = "Entra con tu cuenta y descarga la ISO completa (DVD)."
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

- **Solo para la familia de Red Hat**, que es la que lee [kickstart](https://docs.redhat.com/en/documentation/red_hat_enterprise_linux/10/html/automatically_installing_rhel/index).
- **Pide la ISO completa (DVD), no la de arranque.** Se instala sin red, así que no sirven `url`, `rhsm` ni nada que descargue o registre el sistema. Tampoco hace falta una suscripción para instalarlo.
- **La aplicación añade lo suyo al final**: instalar desde el disco, no preguntar nada, apagar al terminar, cloud-init y la consola de arranque. No lo pongas tú.
- **No escribas contraseñas privadas.** El usuario del alumno lo crea la aplicación en cada laboratorio.
- **Deja aquí lo que es común a todos los laboratorios.** Lo que hay que arreglar o configurar en un ejercicio, como una contraseña olvidada o un `/etc/fstab` equivocado, va en los pasos `prepare` del escenario o del ejercicio: así cada uno empieza de una forma sin instalar otra vez.
- **Si los ejercicios instalan paquetes**, el sistema sin suscripción no tiene de dónde: copia los que hagan falta desde el disco en un `%post --nochroot`, donde está en `/run/install/repo`, y declara un repositorio con ellos.
- **Pruébalo entero** cada vez que lo cambies: un cambio vuelve a instalar el sistema.

## Otros escenarios

Cada archivo empieza por su ruta, y encaja con el ejemplo. Todas las claves están en la [referencia](../docs/reference.md).

| Lo que pide el examen | Cómo se escribe |
| --- | --- |
| Una o varias máquinas Linux | Como en el ejemplo, con más `[[machines]]` y una red en `[[networks]]` |
| Una red que el alumno debe configurar | Un [enlace sin direcciones](#una-red-sin-direcciones) |
| Trabajar en una nube | Un [laboratorio en la cuenta del alumno](#la-cuenta-del-alumno-en-una-nube) |
| Un sistema con licencia | Una fuente [`learner`](#sistemas-que-aporta-el-alumno) |
| Máquinas Windows, o un dominio | Una imagen con [`editions`](#windows), y `restart = true` en los pasos que lo necesiten |
| Un equipo de red | Una imagen con [`shell`](#equipos-de-red) |
| Varias tareas sobre las mismas máquinas | Un simulacro con [`shared-machines`](#simulacros-en-las-mismas-máquinas) |
| Saber qué herramienta ha usado | La comprobación `procedure`, o `tool-limits` para prohibirla |
| Que siga funcionando al reiniciar | `reboot = true` en el ejercicio |
| Una máquina que no arranca, o cuya contraseña de `root` no sabe nadie | `console = ["server"]` en el ejercicio, y romperla en `prepare` |
| Consultar documentación en el examen | Textos en `reference/`, que el alumno abre durante el simulacro |

### La cuenta del alumno en una nube

```toml
# labs/account.toml
title = "Tu cuenta"

[cloud]
service = "aws"
permissions = ["Crear y borrar redes y sus partes, en una región"]
resources = ["AWS::EC2::VPC", "AWS::EC2::Subnet"]
```

```toml
# scenarios/account.toml
title = "Tu cuenta"
lab = "account"

# Ya existe cuando empieza el ejercicio.
[[prepare]]
resource = "AWS::EC2::VPC"
id = "network"
name = "office"
properties = { CidrBlock = "10.20.0.0/16" }
```

```toml
# exercises/divide-network.toml
block = "accounts"
title = "Dividir una red"
scenario = "account"
statement = "En la red `office`, crea la parte `desks`, con el rango `10.20.30.0/24`."

[[solve]]
resource = "AWS::EC2::Subnet"
name = "desks"
properties = { CidrBlock = "10.20.30.0/24", VpcId = "{{resource.network}}" }

[[objectives]]
id = "desks"
title = "La parte existe"
checks = [{ kind = "cloud-resource", resource = "AWS::EC2::Subnet", name = "desks", properties = { CidrBlock = "10.20.30.0/24" } }]
```

- La aplicación crea lo de `prepare`, corrige lo que hay en la cuenta y lo borra al terminar. `{{resource.id}}` es lo que identifica en la nube a un recurso ya creado.
- Un ejercicio que lleva `requires` parte de lo que dejó el anterior. Si el alumno se lo salta, la aplicación lo crea con su `solve`.
- `resources` son los tipos que el alumno puede crear, con el nombre que les da [CloudFormation](https://docs.aws.amazon.com/AWSCloudFormation/latest/TemplateReference/aws-template-resource-type-ref.html). Pon solo los necesarios: son también sus permisos. La aplicación rechaza los que gestionan claves o permisos, como `AWS::IAM::Role`.
- **Puede costar dinero al alumno.** Elige recursos gratuitos siempre que puedas, y dilo en el enunciado cuando no lo sean.
- La aplicación solo hace estos laboratorios con `aws`.

### Una red sin direcciones

```toml
# labs/cable.toml
title = "Dos máquinas y un cable"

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

Las tarjetas no tienen dirección, y ponerla es parte del ejercicio. Un laboratorio puede tener a la vez enlaces y redes normales. No funciona en contenedores ni en una nube.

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
instructions = "Elige la ISO en tu idioma, rellena el formulario y descárgala."
installation = { editions = ["Windows Server 2025 Standard (Desktop Experience)"], language = "es-ES", disk-gib = 64 }

[license]
name = "Windows Server"
url = "https://www.microsoft.com/evalcenter/download-windows-server-2025"
notice = "La evaluación funciona 180 días, y necesita internet en los 10 primeros para activarse."
online-activation = true
```

- **No hay archivo de respuestas.** `editions` tiene aquellas con las que funcionan tus ejercicios, escritas como las tiene la ISO. Se instala la primera que tenga la ISO del alumno. No hace falta la palabra `Evaluation`: para los ejercicios, la completa y la de evaluación son la misma. Para ver las que tiene, abre la ISO en Windows y ejecuta `Get-WindowsImage -ImagePath D:\sources\install.wim`, con su letra.
- **`language` es el de la ISO**, porque hay una por idioma.
- **La licencia es cosa de cada alumno.** La aplicación no pide clave ni activa nada. Enlaza solo a la página oficial, y no subas la ISO a ningún sitio.
- **Varias ediciones son varias imágenes**, con la misma ISO: una con escritorio, otra sin él, otra con el cliente.

Un dominio con dos servidores:

```toml
# labs/domain.toml
title = "Un dominio"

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
title = "El dominio de la oficina"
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

# Contesta antes de que el dominio esté listo.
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
title = "Crear una unidad organizativa"
scenario = "domain"
statement = "En el dominio `office.test`, crea la unidad organizativa `Sales`."

[[solve]]
machine = "dc1"
run = "New-ADOrganizationalUnit Sales"

[[objectives]]
id = "exists"
title = "La unidad existe"
checks = [{ kind = "command", machine = "dc1", run = "[adsi]::Exists('LDAP://localhost/OU=Sales,DC=office,DC=test')", output-equals = "True", retry-seconds = 30 }]
```

- **`restart = true`** va en el paso que lo necesita. No reinicies en la propia orden: la aplicación no sabría cuándo termina.
- **`$ErrorActionPreference = 'Stop'`** hace que un paso con varias órdenes falle en la primera que falle. Sin eso solo cuenta la última.
- **Después de crear un dominio, espera a que conteste**, como en el ejemplo. Cuando la máquina arranca, órdenes como `Get-ADUser` tardan más de un minuto en funcionar. En las comprobaciones pregunta al propio directorio con `[adsi]`, que contesta antes, y usa `retry-seconds`.
- **El dominio termina en `.test`.** El DNS de Windows Server 2025 no admite una zona que termine en `.example`: el dominio se crea sin ella, no se muestra ningún error y ninguna máquina puede unirse.
- **El usuario del alumno y el administrador tienen la misma contraseña en todas las máquinas**, y la aplicación la muestra. Al crear el dominio, los de esa máquina pasan a ser sus usuarios.
- **En una máquina que pertenece al dominio, el alumno entra con el usuario de la máquina.** En el escritorio, o escribiendo el usuario del dominio al conectarse desde un terminal, entra con el otro.
- **Cada adaptador se llama como su red**, por ejemplo `lan`.
- **El escritorio necesita memoria.** Prueba el laboratorio con el mínimo que escribas, y cuenta cuánto suman todas las máquinas.

### Equipos de red

```toml
# images/switch.toml
title = "Conmutador"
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
instructions = "Entra con tu cuenta y descarga el disco para máquinas virtuales."
```

`shell` explica cómo se habla con el equipo por su consola: qué aparece cuando espera una orden, qué se escribe antes que nada y cómo es un error. Los pasos y las comprobaciones son órdenes, como `run = "show vlan brief"`. **La aplicación todavía no hace laboratorios con estas imágenes:** el formato ya las admite, para que se puedan ir escribiendo.

### Simulacros en las mismas máquinas

```toml
# exams/one-server.toml
title = "Un servidor"
duration-minutes = 60
pass = { score = 70, official = false }
shared-machines = true

[[sections]]
id = "practice"
title = "Práctica"
exercises = ["create-user", "share-folder"]
```

Sin `shared-machines`, cada ejercicio tiene su propio punto de partida, y un error en uno no afecta a los demás. Con esa clave, los del mismo escenario ocurren a la vez en las mismas máquinas, como en los exámenes que tienen un solo entorno.

### Qué versión declarar

`standard` dice qué versión del formato usas. Las aplicaciones nuevas leen las certificaciones anteriores, así que no hay que cambiarla sin motivo. La referencia indica desde qué versión existe cada clave, y el validador avisa si usas una más nueva que la declarada.

## Consejos

- **Comprueba el resultado, no el método.** Usa `procedure` solo si el examen real exige una herramienta concreta.
- **Un objetivo, una idea.** El alumno ve cuáles ha fallado.
- **Encadena los ejercicios** con `requires` cuando uno empieza donde acaba otro. Si uno borra lo que otros necesitan, decláralo con `undoes`.
- **Declara el mínimo que hayas probado.** Por debajo de él, la aplicación no arranca el laboratorio.
- **No cuentes con el nombre de un disco adicional.** Puede ser `sda` en un arranque y `sdb` en el siguiente. Busca el que no tiene particiones, o búscalo por su tamaño, y móntalo por su UUID.
- **Usa descargas de una versión exacta**, nunca la dirección de la última. Su contenido cambia y la huella dejaría de coincidir.
- **Copia la huella** que publica quien hace el sistema. Se admiten SHA-256 y SHA-512.
- **Indica de dónde salen los datos del examen**, en `sources`, con la fecha. Si la nota de corte no se publica, usa `official = false`.
- **Sube `version`** cada vez que publiques, y `revision` en lo que ahora pida algo distinto.

## Traducirla

Repite la ruta del archivo dentro de `translations/<idioma>/` y escribe solo los textos. Lo que falte se muestra en el idioma original. `validator check` dice cuántos quedan.

## Publicarla

1. Ejecuta `validator index .` cada vez que cambie algo.
2. Sube el catálogo a un repositorio público, por ejemplo de GitHub, con todos sus archivos, también `.gitattributes`: hace que sean iguales en todos los sistemas y coincidan con el índice.
3. Los alumnos vinculan la dirección de tu repositorio en **Catálogo**.

## Qué no puedes incluir

- Preguntas reales de examen, ni siquiera reescritas de memoria. Los acuerdos de los exámenes suelen prohibirlo.
- Sistemas o programas cuya licencia impide compartirlos. Usa una fuente `learner`, como se explica en [Sistemas que aporta el alumno](#sistemas-que-aporta-el-alumno).
- Contraseñas o claves privadas. Todo lo que hay en una certificación es público.
