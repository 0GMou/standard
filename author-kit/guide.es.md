# Guía del autor

[English](guide.md)

Cómo crear una certificación: un curso completo con teoría, preguntas, práctica y simulacros. No hace falta programar. Escribes archivos de texto, y el validador dice qué está mal y en qué línea.

## Empezar

1. Descarga el [validador](../README.es.md#validador). Después abre una terminal en la carpeta en la que vayas a trabajar.
2. Crea un catálogo, que es la carpeta de tus certificaciones, y dentro una certificación. El nombre de su carpeta es su id, en minúsculas y con guiones:

   ```sh
   validator catalog mi-catalogo
   cd mi-catalogo
   validator new certifications/mi-certificacion --example
   ```

   `--example` la crea con un ejemplo pequeño de todo: teoría, preguntas, dos ejercicios con su laboratorio, un simulacro y una traducción. Sin esa opción está casi vacía.

3. Cambia los textos de `catalog.toml` y los archivos de la certificación, con cualquier editor de texto. Con `language = "es"` la escribes en español, y entonces sobra `translations/es/`.
4. Compruébalo todo cuando quieras, y corrige lo que diga. Si no hay errores, también pone al día `index.json`, la lista de lo que tiene el catálogo:

   ```sh
   validator index . --language es
   ```

## Probarla en la aplicación

1. En **Catálogo**, elige **Vincular un catálogo** y escribe la ruta de la carpeta `mi-catalogo`.
2. Instala la certificación. Desde ese momento, lo que guardas en la carpeta se ve en la aplicación al cabo de un par de segundos, sin cambiar `version` ni generar el índice. Si hay un error, la página lo dice, con su archivo y su línea, y se sigue viendo lo último que estaba bien.
3. En cada ejercicio, elige **Probar la solución**. La aplicación lo prepara, lo corrige, ejecuta sus pasos `solve` y lo corrige otra vez. Al principio debe fallar, y al final debe estar todo conseguido.
4. Haz también los ejercicios como un alumno, siguiendo tu propia solución escrita.

Para probar todos los ejercicios seguidos, por ejemplo antes de publicar, usa la aplicación desde una terminal:

```sh
platform --test mi-catalogo
platform --test mi-catalogo --only mi-certificacion/create-user
```

Dice cómo ha ido cada uno y termina con un error si alguno falla, así que también sirve en un servicio de integración continua que tenga máquinas virtuales. No toca lo que tienes en la aplicación. En PowerShell de Windows, añade `| Out-Host` para ver lo que dice. Lo que mira `procedure` no se puede probar así, porque depende de los programas que usa una persona.

## Crearla con una IA

Esta orden reúne en un solo archivo la guía, el formato, la referencia y el ejemplo completo:

```sh
validator guide --language es > guia-completa.md
```

Dáselo a la IA con tu petición y con estas reglas:

> Sigue solo este documento. No inventes claves. Escribe preguntas originales: nunca preguntas reales de examen, ni siquiera de memoria. Si no conoces un dato, una dirección de descarga o una huella, dilo en vez de inventarlo. Entrega cada archivo con su ruta completa.

Después ejecuta `validator index . --language es` en la carpeta del catálogo y pásale los errores hasta que no quede ninguno. El validador revisa la forma, no el contenido: **alguien que conozca el tema debe revisar las respuestas y probar cada ejercicio**.

## Orden de trabajo

1. **Bloques**, en `certification.toml`: los temas. Si el examen publica sus objetivos, cópialos en [`syllabus`](#el-temario).
2. **Teoría**, en `lessons/`: un `.toml` con el bloque y el título, y un `.md` con el texto.
3. **Preguntas**, en `questions/`.
4. **Práctica**: primero la imagen y después el laboratorio, las variables, el escenario y los ejercicios. Antes de escribirlos, dibuja los [estados que los unen](#prácticas-que-cambian-cada-vez).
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
| Gestionar una nube desde una máquina, o unir las dos | Un laboratorio con [máquinas y nube](#máquinas-y-nube-a-la-vez) |
| Un sistema con licencia | Una fuente [`learner`](#sistemas-que-aporta-el-alumno) |
| Máquinas Windows, o un dominio | Una imagen con [`editions`](#windows), y `restart = true` en los pasos que lo necesiten |
| Algo que tarda en prepararse, como un clúster | Un laboratorio con [`keep-prepared`](#un-laboratorio-que-tarda-en-prepararse) |
| Una clave o licencia del alumno | [`learner-data`](#datos-que-aporta-el-alumno) en el laboratorio |
| Un equipo de red | Una imagen con [`shell`](#equipos-de-red) |
| Equipos de Cisco | Una imagen de un [simulador](#equipos-de-cisco) |
| Prácticas, simulacros y tests que cambian cada vez | [Estados](#prácticas-que-cambian-cada-vez) que unen los ejercicios, y `draw` |
| Varias tareas sobre las mismas máquinas | Un simulacro con [`shared-machines`](#simulacros-en-las-mismas-máquinas) |
| Saber qué herramienta ha usado | La comprobación `procedure`, o `tool-limits` para prohibirla |
| Que siga funcionando al reiniciar | `reboot = true` en el ejercicio |
| Investigar en las máquinas y contestar con lo que se encuentra | [`accepted`](#contestar-con-lo-que-se-encuentra) en el objetivo |
| Automatizar algo, como con Ansible o un script | Un ejercicio que se comprueba en [máquinas limpias](#comprobar-en-máquinas-limpias) |
| Ver en el navegador la página de un servidor o de un panel | [`pages`](#páginas-de-una-máquina) en la máquina |
| Partes con su propio tiempo, descansos o una nota mínima en cada una | Un [simulacro por partes](#simulacros-por-partes) |
| Un caso con varias preguntas que van juntas | `together = true` en el conjunto de preguntas |
| Cálculos, órdenes a medio escribir o señalar en un dibujo | Los [tipos de pregunta](#tipos-de-pregunta) `number`, `gaps` y `hotspot` |
| Una máquina que no arranca, o cuya contraseña de `root` no sabe nadie | `console = ["server"]` en el ejercicio, y romperla en `prepare` |
| Instalar otras máquinas por la red (PXE) | Una máquina con [`empty = true`](#una-máquina-vacía-que-se-instala-por-la-red) |
| Consultar documentación en el examen | Textos en `reference/`, que el alumno abre durante el simulacro |

### La cuenta del alumno en una nube

```toml
# labs/account.toml
title = "Tu cuenta"

[cloud]
service = "aws"
permissions = ["Crear y borrar redes y sus partes, en una región"]
resources = ["AWS::EC2::Subnet", "AWS::EC2::VPC"]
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
- `resources` son los tipos que el alumno puede crear, con el nombre que les da [CloudFormation](https://docs.aws.amazon.com/AWSCloudFormation/latest/TemplateReference/aws-template-resource-type-ref.html). Pon solo los necesarios: son también sus permisos. La aplicación rechaza los que gestionan claves o permisos, como `AWS::IAM::Role`, y los que no pueden existir sin un rol, como `AWS::Lambda::Function`, porque la clave del laboratorio no puede asignarlo. Tampoco admite `AWS::SSM::Association` ni `AWS::SSM::MaintenanceWindowTask`, que ejecutan órdenes en máquinas que el alumno ya tenía. Con un tipo que puede llevar un rol, como `AWS::EC2::Instance`, el laboratorio no se abre si el alumno ya tiene algo de ese tipo con uno, o si AWS no dice si lo lleva, como en `AWS::EC2::LaunchTemplate`.
- **Puede costar dinero al alumno.** Elige recursos gratuitos siempre que puedas, y dilo en el enunciado cuando no lo sean.
- La aplicación solo hace estos laboratorios con `aws`.

### Máquinas y nube a la vez

```toml
# labs/bridge.toml
title = "Una oficina con parte en la nube"

[cloud]
service = "aws"
permissions = ["Crear y borrar redes y sus partes, en una región"]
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
title = "Oficina y nube"
lab = "bridge"

[[prepare]]
resource = "AWS::EC2::VPC"
id = "remote"
name = "remote"
properties = { CidrBlock = "10.60.0.0/16" }

# Va después, así que ya sabe cómo se llama la red.
[[prepare]]
run = "echo 'network = {{resource.remote}}' > /etc/remote.conf"
```

```toml
# exercises/extend-office.toml
block = "accounts"
title = "Ampliar la oficina"
scenario = "bridge"
statement = "En la red que dice `/etc/remote.conf`, crea la parte `desks`, con el rango `10.60.30.0/24`. Escribe ese rango en `/etc/remote-range`."

[[objectives]]
id = "desks"
title = "La parte existe"
checks = [{ kind = "cloud-resource", resource = "AWS::EC2::Subnet", name = "desks", properties = { CidrBlock = "10.60.30.0/24" } }]

[[objectives]]
id = "range"
title = "La oficina la conoce"
checks = [{ kind = "file", path = "/etc/remote-range", contains = "10.60.30.0/24" }]
```

- Las máquinas se crean en el equipo del alumno, en su servidor o en una nube, como las de cualquier laboratorio.
- **La clave de la cuenta no llega a las máquinas.** Si hace falta en una, el alumno la copia desde la aplicación y la pega allí. Dura una hora. Instala en `prepare` la herramienta que vaya a usar.
- **Al volver a empezar un ejercicio se vacía la cuenta y se prepara todo otra vez.** Lo que tarda en instalarse va en el `prepare` del laboratorio, sin ningún `resource`: así solo se hace una vez.
- Todavía no se pueden usar en un simulacro.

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
installation = { editions = ["Windows Server 2025 Standard (experiencia de escritorio)"], language = "es-ES", disk-gib = 64 }

[license]
name = "Windows Server"
url = "https://www.microsoft.com/evalcenter/download-windows-server-2025"
notice = "La evaluación funciona 180 días, y necesita internet en los 10 primeros para activarse."
online-activation = true
```

- **No hay archivo de respuestas.** `editions` tiene aquellas con las que funcionan tus ejercicios, escritas como las tiene la ISO. Se instala la primera que tenga la ISO del alumno. No hace falta la palabra `Evaluation`: para los ejercicios, la completa y la de evaluación son la misma. Para ver las que tiene, abre la ISO en Windows y ejecuta `Get-WindowsImage -ImagePath D:\sources\install.wim`, con su letra.
- **`language` es el de la ISO**, porque hay una por idioma. Cada una llama a sus ediciones a su manera: la inglesa dice `(Desktop Experience)`.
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
- **`as-learner` sigue funcionando si el alumno cambia su contraseña**, pero entonces no llega a las carpetas compartidas de otras máquinas ni a lo que Windows cifra para ese usuario. No pidas las dos cosas en el mismo ejercicio.
- **Cada adaptador se llama como su red**, por ejemplo `lan`.
- **El escritorio necesita memoria.** Prueba el laboratorio con el mínimo que escribas, y cuenta cuánto suman todas las máquinas.

### Un laboratorio que tarda en prepararse

```toml
# labs/cluster.toml
title = "Clúster de dos máquinas"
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

La aplicación hace estos pasos la primera vez, apaga las máquinas y las guarda. Los laboratorios siguientes empiezan desde ahí, y en segundos o pocos minutos están listos para el `prepare` del escenario.

- **Todo tiene que volver solo después de reiniciar**: activa los servicios y no dejes nada solo en memoria o en `/tmp`.
- **Lo que cambia cada vez va en el escenario.** Las variables del laboratorio conservan el valor de la primera vez.
- **Espera a que termine lo que ponen en marcha los pasos**, por ejemplo con `kubectl wait`: cuando acaba el último, las máquinas se apagan.
- **Ocupa disco**: una copia del disco de cada máquina, que el alumno puede borrar en Ajustes.
- **No con Windows**: un laboratorio con una máquina que lo tenga se prepara cada vez.
- Cambiar el laboratorio, sus imágenes, `scripts/` o `files/` lo prepara otra vez.

### Datos que aporta el alumno

Para lo que solo tiene el alumno, como la clave de una suscripción o una licencia:

```toml
# certification.toml, al final
[[learner-data]]
id = "activation-key"
title = "Clave de activación"
instructions = "Entra con tu cuenta y crea una clave. Sirve para instalar los paquetes de los ejercicios."
url = "https://vendor.example/keys"
```

```toml
# labs/registered.toml
title = "Servidor registrado"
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

- La aplicación lo pide una vez, antes de crear el primer laboratorio que lo necesita, y lo guarda en el almacén de claves de su sistema. No aparece en el registro, ni en las copias, ni en la certificación.
- **Llega a los pasos `run` y `script` como variable de entorno**: `LEARNER_` y su `id`, en mayúsculas y con `_`. No se puede poner en los textos, en los archivos ni en las comprobaciones.
- **`release` devuelve lo que la máquina ocupa fuera**, y se ejecuta antes de borrarla. Sin él, cada laboratorio borrado seguiría contando en la cuenta del alumno. Tiene diez minutos en total, pidan lo que pidan sus pasos, y después el laboratorio se borra en cualquier caso.
- **Con `keep-prepared`**, quita el registro al final de `prepare` y hazlo en el escenario: lo guardado se copia en cada laboratorio. Cuando el alumno cambia o borra el dato, se borra lo que se guardó con él.
- `secret = false` lo muestra al escribirlo, para lo que no hay que esconder, y `pattern` avisa si no tiene la forma correcta.
- Pide solo lo imprescindible: el alumno ve qué certificación lo pide y para qué.

### Una máquina vacía que se instala por la red

```toml
# labs/rollout.toml
title = "Un servidor y una máquina vacía"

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
title = "Una máquina nueva"
lab = "rollout"

# Lo que no se pide montar ya está hecho.
[[prepare]]
run = "apt-get update && apt-get install --yes dnsmasq && systemctl stop dnsmasq"
timeout-seconds = 300
```

```toml
# exercises/install-by-network.toml
block = "accounts"
title = "Instalar una máquina por la red"
scenario = "rollout"
minutes = 60
statement = """
Prepara `server` para que `blank`, cuya tarjeta es `{{machine.blank.mac}}`, se instale sola por la red.
Tiene que quedar con la dirección `{{machine.blank.address}}` y admitir SSH.
Enciéndela cuando el servidor esté listo, y corrige cuando haya terminado."""

[[objectives]]
id = "reserved"
title = "Su dirección está reservada"
checks = [{ kind = "command", run = "grep -rqi '{{machine.blank.mac}}.*{{machine.blank.address}}' /etc/dnsmasq.conf /etc/dnsmasq.d" }]

[[objectives]]
id = "installed"
title = "Está instalada y admite SSH"
checks = [{ kind = "port", machine = "blank", from = "server", port = 22, retry-seconds = 120 }]
```

- **Arranca desde su disco y, mientras no tenga nada, desde sus redes.** Usa UEFI, sin arranque seguro. El alumno la apaga y la enciende desde la aplicación.
- **La aplicación no puede entrar en ella**, ni antes ni después. Se comprueba desde otra máquina: con `port` y `from`, o con un `command` que le pregunte algo, por ejemplo por SSH.
- `address` no se la da nadie: es la que tiene que darle el servidor del alumno.
- **No tiene internet**, aunque su red lo tenga. Los paquetes tienen que salir del servidor o pasar por él.
- Recibe la memoria de `minimum`. Los instaladores suelen pedir 2 GiB o más.
- En Hyper-V se ve su pantalla. En los demás entornos solo hay una consola de texto: pide en el enunciado que el arranque lleve `console=ttyS0`.
- Funciona en Hyper-V, KVM y Proxmox, no en contenedores ni en una nube.

### Equipos de red

```toml
# images/switch.toml
title = "Conmutador"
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
instructions = "Entra con tu cuenta y descarga el disco para máquinas virtuales."
```

`shell` explica cómo se habla con el equipo por su consola: qué aparece cuando espera una orden, qué se escribe antes que nada y cómo es un error. Conviene que `begin` empiece por dejar los permisos, como hace `disable`: así se sabe enseguida si el alumno ha puesto una contraseña que la aplicación no conoce. Después, que apague lo que el equipo pueda estar escribiendo por su cuenta, como hace `undebug all`, porque se mezcla con las respuestas. No lo hagas con una orden que se quede en la configuración, como `no logging console`. `notice` es para lo que parece un error y solo avisa de algo. Los pasos y las comprobaciones son órdenes, como `run = "show vlan brief"`. `save` guarda la configuración antes de apagar el equipo.

Algunos equipos no tienen lo que UEFI necesita para arrancar, como el CHR de MikroTik. Su imagen lleva entonces `firmware = "bios"`. Si no lo sabes, prueba el disco: con el que no es, la consola no dice nada.

Si un ejercicio hace que el alumno cambie una contraseña del equipo, escríbela en el ejercicio. Sin ella, la aplicación no podría entrar a comprobar:

```toml
credentials = [{ machine = "switch", user = "admin", password = "{{var.password}}" }]
```

### Equipos de Cisco

La licencia de Cisco solo permite usar sus imágenes dentro de Cisco Modeling Labs (CML), cuya edición gratuita enciende 5 equipos a la vez y 5 ordenadores más. El alumno lo tiene, y la aplicación hace el laboratorio en él:

```toml
# images/router.toml
title = "Router Cisco"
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

- `node` es `iol-xe` para un router e `ioll2-xe` para un conmutador. Los demás equipos de CML tienen su propio nombre, en su lista de definiciones de nodos.
- Todas las máquinas del laboratorio tienen que estar en CML. Un ordenador puede ser `alpine`, con su propio `shell`.
- Para volver atrás solo se conserva lo que escribe `configuration`. Pon `vtp mode transparent` en el `prepare` de cada conmutador, para que sus VLAN estén ahí.
- Entre dos equipos usa una red con `kind = "link"`: es un cable, como en un armario real, así que une dos y ninguno más.
- Los nombres de las tarjetas son los del equipo: la primera de `iol-xe` es `Ethernet0/0`.
- Nadie registra lo que se escribe en un equipo de red. Comprueba lo que tiene con `command`, porque para él no hay `procedure`, ni `tool-limits` si el laboratorio solo tiene equipos de red.

### Prácticas que cambian cada vez

Para que el alumno entienda en lugar de memorizar, escribe una batería de ejercicios por bloque y deja que la aplicación sortee algunos. No se unen nombrándose unos a otros, sino por **estados**: lo que cada uno deja (`gives`), necesita (`requires`) y destruye (`undoes`). Cualquier ejercicio que deje `user` puede ir antes de cualquiera que necesite `user`.

```toml
# scenarios/ladder.toml
title = "Una escalera de cuentas"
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
title = "Crear un usuario"
scenario = "ladder"
gives = ["user"]
level = "easy"
minutes = 3
statement = "Crea el usuario `{{var.user}}`, con carpeta personal."

[[solve]]
run = "useradd -m {{var.user}}"

[[objectives]]
id = "exists"
title = "Existe el usuario {{var.user}}"
checks = [{ kind = "user", name = "{{var.user}}" }]
```

```toml
# exercises/add-numbered-account.toml
block = "accounts"
title = "Crear un usuario con un número"
scenario = "ladder"
gives = ["user"]
minutes = 4
statement = "Crea el usuario `{{var.user}}`, con carpeta personal y el UID 1500."

[[solve]]
run = "useradd -m -u 1500 {{var.user}}"

[[objectives]]
id = "number"
title = "El usuario {{var.user}} tiene el UID 1500"
checks = [{ kind = "user", name = "{{var.user}}", uid = 1500 }]
```

```toml
# exercises/allow-sudo.toml
block = "accounts"
title = "Hacer administrador al usuario"
scenario = "ladder"
requires = ["user"]
gives = ["administrator"]
minutes = 3
statement = "Haz que `{{var.user}}` pueda usar `sudo`, con el grupo que tiene el sistema para eso."

[[solve]]
run = "usermod -aG sudo {{var.user}}"

[[objectives]]
id = "in-group"
title = "{{var.user}} pertenece al grupo sudo"
checks = [{ kind = "user", name = "{{var.user}}", groups = ["sudo"] }]
```

```toml
# exercises/forbid-sudo.toml
block = "accounts"
title = "Quitar el permiso"
scenario = "ladder"
requires = ["administrator"]
undoes = ["administrator"]
minutes = 3
statement = "`{{var.user}}` debe dejar de ser administrador, pero conservar su cuenta."

[[solve]]
run = "gpasswd -d {{var.user}} sudo"

[[objectives]]
id = "out-of-group"
title = "{{var.user}} no está en el grupo sudo"
checks = [{ kind = "command", run = "id -nG {{var.user}} | grep -qw sudo", exit-code = 1 }]
```

```toml
# exercises/forbid-and-delete.toml
block = "accounts"
title = "Quitar el permiso y borrar a un invitado"
scenario = "ladder"
requires = ["administrator"]
undoes = ["administrator"]
level = "hard"
minutes = 5
statement = "`{{var.user}}` debe dejar de ser administrador. Borra también al usuario `{{var.guest}}`, con su carpeta personal."

[[prepare]]
run = "id {{var.guest}} || useradd -m {{var.guest}}"

[[solve]]
run = "gpasswd -d {{var.user}} sudo && userdel -r {{var.guest}}"

[[objectives]]
id = "out-of-group"
title = "{{var.user}} no está en el grupo sudo"
checks = [{ kind = "command", run = "id -nG {{var.user}} | grep -qw sudo", exit-code = 1 }]

[[objectives]]
id = "deleted"
title = "No existe el usuario {{var.guest}}"
checks = [{ kind = "user", name = "{{var.guest}}", exists = false }]
```

`draw = { accounts = 3 }` saca cada vez tres ejercicios del bloque `accounts`. Aquí hay cuatro prácticas: uno de los dos que crean al usuario, el que le da el permiso y uno de los dos que se lo quitan. También cambian los valores de las variables.

- **Deja el mismo estado en varios ejercicios.** Son formas de dar el mismo paso, así que solo sale uno de ellos. Esto es lo que multiplica las prácticas: con tres formas en cada uno de cuatro pasos hay 81.
- **Cada estado es una promesa.** Todos los que lo dejan, dejan lo mismo: el mismo usuario, la misma ruta. Un ejercicio tiene que funcionar detrás de cualquiera de los que dejan lo que necesita, y tiene que deshacer lo que haya hecho cualquiera de ellos. Si uno da el permiso con el grupo y otro con un archivo, quien lo quita tiene que mirar los dos. Si no dejan lo mismo, son dos estados distintos.
- **Lo que solo usa un ejercicio va en su `prepare`**, como el invitado del último. Si otro ejercicio también lo crea, conviértelo en un estado y déjalo allí.
- **Escribe el enunciado para que se entienda solo**, sin hablar del ejercicio anterior: no siempre es el mismo.
- **Escribe `solve` en todos.** Si el alumno falla uno o se lo salta, la aplicación lo deja resuelto antes del siguiente.
- **Escribe el doble de ejercicios de los que sortees, o más.** El validador avisa cuando el sorteo siempre saca los mismos (`same-practice`) y cuando un ejercicio no puede salir nunca (`never-drawn`).
- **Indica los `minutes` y el `level`** (`easy`, `medium` o `hard`) de cada uno. Los simulacros los usan para ser igual de difíciles cada vez.

`platform --test` prueba cada ejercicio detrás de cada uno que puede ir antes, así que encuentra los que solo funcionan detrás de uno de ellos.

Un simulacro también puede sortear sus tareas, tantas como tenga el real de cada bloque:

```toml
# exams/drawn.toml
title = "Distinto cada vez"
duration-minutes = 20
pass = { score = 70, official = false }

[[sections]]
id = "practice"
title = "Práctica"
exercises = ["add-account", "add-numbered-account", "allow-sudo", "forbid-sudo", "forbid-and-delete"]
draw = { accounts = 2 }
```

Cada tarea empieza con lo que necesita ya resuelto, así que un error en una no cuenta dos veces. Con [`shared-machines`](#simulacros-en-las-mismas-máquinas), dos tareas que dependen una de otra nunca salen juntas, así que escribe en cada bloque varias escaleras que no se necesiten entre sí.

En los tests es `count`: con `count = 10` en un conjunto de preguntas, cada intento pregunta diez, primero las que han salido menos veces. Escribe tres o cuatro preguntas por cada punto del temario, que lo pregunten de formas distintas.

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

### Simulacros por partes

```toml
# exams/watch.toml
title = "Una guardia entera"
duration-minutes = 40
pass = { score = 60, official = false }
navigation = "by-section"

[[sections]]
id = "theory"
title = "Antes de subir"
questions = ["basics", "lamp"]
quotas = { basics = 2 }
minimum = 50
duration-minutes = 15
break-minutes = 5
allowed-material = []

[[sections]]
id = "practice"
title = "En la torre"
exercises = ["automate-web"]
```

`duration-minutes` es el tiempo de esa parte, dentro del total. `break-minutes` es el descanso que puede tomarse después, con los relojes parados. `minimum` es el porcentaje sin el que no se aprueba, aunque la nota total llegue. `quotas` dice cuántas preguntas salen de cada conjunto.

### Comprobar en máquinas limpias

```toml
# labs/site.toml
title = "Dos servidores web"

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
title = "Dos servidores web"
lab = "site"
```

```toml
# exercises/automate-web.toml
block = "files"
title = "Automatizar los servidores web"
scenario = "site"
statement = "Escribe `~/site.yml` en `control`. Debe dejar `web1` y `web2` con el servicio web en marcha."
clean = ["web1", "web2"]

[[apply]]
machine = "control"
as-learner = true
run = "ansible-playbook ~/site.yml"
timeout-seconds = 600

[[objectives]]
id = "running"
title = "El servicio está en marcha en las dos máquinas"
checks = [
  { kind = "service", machine = "web1", name = "nginx", running = true },
  { kind = "service", machine = "web2", name = "nginx", running = true },
]
```

Al corregir, `web1` y `web2` vuelven a como las dio el ejercicio, se ejecuta lo de `apply` y se comprueba el resultado. Así se sabe que lo hace la automatización, y no que el alumno lo hizo a mano. Después lo recupera todo como lo dejó. En un contenedor o en una nube solo vuelven `web1` y `web2`, y lo que `apply` hace en las demás se queda. Lo que escribe el alumno tiene que estar en una máquina que no esté en `clean`. Los pasos `prepare` del escenario dejan antes lo que la automatización necesita: aquí, Ansible en `control` y su clave SSH en las otras dos.

### Contestar con lo que se encuentra

```toml
# variables/traces.toml
[intruder]
kind = "choice"
values = ["192.0.2.14", "192.0.2.77", "198.51.100.9"]
```

```toml
# exercises/find-intruder.toml
block = "files"
title = "Encontrar al intruso"
scenario = "office"
variables = ["traces"]
statement = "Alguien ha intentado entrar muchas veces como `root`. Los intentos están en `/var/log/gate.log`."

[[prepare]]
run = """
for number in $(seq 9); do echo "refused olga 192.0.2.$number"; done > /var/log/gate.log
for number in $(seq 40); do echo "refused root {{var.intruder}}"; done >> /var/log/gate.log
"""

[[objectives]]
id = "address"
title = "Dirección del intruso"
accepted = ["{{var.intruder}}"]
```

El alumno escribe la respuesta junto al objetivo. Un objetivo también puede llevar `checks`, para lo que hay que averiguar y después arreglar. Di en el título qué hay que escribir y cómo, y pon en `accepted` todas las formas correctas de escribirlo.

### Páginas de una máquina

En el laboratorio:

```toml
[[machines]]
id = "control"
pages = [{ id = "panel", title = "El panel", port = 8080 }]
```

La aplicación pone un botón que abre esa página en el navegador del alumno, sin dar internet al laboratorio ni abrir su red. Con `scheme = "https"`, el navegador avisa si no conoce el certificado.

### El temario

En `certification.toml`:

```toml
report = "https://github.com/mi-cuenta/mi-catalogo/issues"

[[syllabus]]
id = "permissions"
block = "accounts"
number = "1.2"
title = "Gestionar los permisos de los archivos"
```

Después, cada lección, conjunto de preguntas o ejercicio dice qué puntos trabaja: `covers = ["permissions"]`. El validador avisa de los puntos que nada cubre, y el alumno ve cómo lleva cada uno y cómo le ha ido en ellos en el simulacro. `report` es la página en la que puede avisar de un error.

### Tipos de pregunta

```toml
# questions/lamp.toml
block = "files"
title = "La lámpara"

[[questions]]
id = "turns"
kind = "number"
text = "¿Cuántas vueltas da en un minuto?"
value = 15
tolerance = 0.5
unit = "vueltas"

[[questions]]
id = "order"
kind = "gaps"
text = "Completa la orden: `systemctl {{gap.action}} --now {{gap.service}}`"
gaps = [
  { id = "action", accepted = ["enable"], decoys = ["start", "reload"] },
  { id = "service", accepted = ["lamp", "lamp.service"] },
]

[[questions]]
id = "who"
kind = "hotspot"
text = "¿Qué máquina hace girar la lámpara?"
image = "assets/plan.svg"
answers = ["beacon"]
areas = [
  { id = "control", title = "Máquina de la izquierda", x = 7, y = 28, width = 26, height = 44 },
  { id = "beacon", title = "Máquina de la derecha", x = 67, y = 28, width = 26, height = 44 },
]

[[questions]]
id = "best"
kind = "single"
text = "¿Cuál es la mejor forma de dejarla lista?"
answer = "script"
options = [
  { id = "script", text = "Con un script", explanation = "Da siempre el mismo resultado." },
  { id = "notes", text = "A mano, con una lista", explanation = "Funciona, pero depende de quien la siga.", credit = 0.5 },
]
```

Un hueco con `decoys` se elige de una lista, y sin ellos se escribe. Las medidas de un área son porcentajes de la imagen. `credit` da parte de los puntos a una opción que funciona pero no es la mejor. Los demás tipos son `multiple`, `order`, `match` y `text`.

Para elegir algunas acciones entre varias y además ordenarlas, usa `match`, con los pasos a la izquierda y lo que sobra en `decoys`:

```toml
# questions/steps.toml
block = "files"
title = "El arranque de la lámpara"

[[questions]]
id = "steps"
kind = "match"
text = "Elige las tres acciones que dejan la lámpara girando, en orden."
decoys = ["Reiniciar el equipo"]
pairs = [
  { id = "first", left = "Paso 1", right = "Copiar el archivo del servicio" },
  { id = "second", left = "Paso 2", right = "Volver a leer los servicios" },
  { id = "third", left = "Paso 3", right = "Encender el servicio" },
]
```

`penalty` es la parte de los puntos que quita una respuesta incorrecta. Si el examen real la tiene, escríbela en el simulacro y no en las preguntas, porque las mismas pueden estar en otros: `penalty = 0.25` quita una respuesta correcta por cada cuatro incorrectas. Una en blanco nunca quita nada.

### Lo que puede llevar una lección

```markdown
![Vuelta de la lámpara de noche](assets/lamp.webm "assets/lamp.vtt")

> [!WARNING]
> Lo que solo se hace a mano se pierde con la máquina.

Descarga la [tabla de firmas](files/signatures.txt) y haz el [ejercicio](exercises/create-user.toml).
```

- Imágenes, vídeos y sonidos van en `assets/`, y se escriben igual. Entre comillas van los subtítulos, y entre corchetes lo que se dice a quien no los ve.
- Los avisos son `NOTE`, `TIP`, `IMPORTANT`, `WARNING` y `CAUTION`.
- Un enlace a `files/` se descarga, y uno a otra lección, unas preguntas, un ejercicio o un simulacro lleva a él. Para ir a un apartado de una lección, añade su título: `lessons/accounts.md#grupos-de-usuarios`.
- Un archivo de `assets/` o de `files/` puede tener su traducción, en `translations/<idioma>/` y con la misma ruta.

### Qué versión declarar

`standard` dice qué versión del formato usas. Hoy solo existe la `1.0`. Las aplicaciones nuevas leerán las certificaciones anteriores, así que no habrá que cambiarla sin motivo. La referencia indicará desde qué versión existe cada clave nueva, y el validador avisará si usas una más nueva que la declarada.

## Consejos

- **Comprueba el resultado, no el método.** Usa `procedure` solo si el examen real exige una herramienta concreta. No sirve en un ejercicio sobre la auditoría del sistema, como `auditd`, `auditpol` o borrar sus registros: es lo que mira la aplicación para saber qué programas se han usado.
- **Un objetivo, una idea.** El alumno ve cuáles ha fallado. Con `advice` le dices además qué repasar cuando falla.
- **Guarda tus notas en la propia certificación**, con claves que empiecen por `x-`, como `x-reviewed = "2027-01-15"`. La aplicación no las mira.
- **Encadena los ejercicios** con `requires` cuando uno empieza donde acaba otro. Si uno borra lo que otros necesitan, decláralo con `undoes`. Para tener [prácticas distintas](#prácticas-que-cambian-cada-vez), únelos por estados.
- **Declara el mínimo que hayas probado.** Por debajo de él, la aplicación no arranca el laboratorio.
- **No cuentes con el nombre de un disco adicional.** Puede ser `sda` en un arranque y `sdb` en el siguiente. Busca el que no tiene particiones, o búscalo por su tamaño, y móntalo por su UUID.
- **Usa descargas de una versión exacta**, nunca la dirección de la última. Su contenido cambia y la huella dejaría de coincidir.
- **Copia la huella** que publica quien hace el sistema. Se admiten SHA-256 y SHA-512.
- **Indica de dónde salen los datos del examen**, en `sources`, con la fecha. Si la nota de corte no se publica, usa `official = false`.
- **Sube `version`** cada vez que publiques, cuenta los cambios en `CHANGELOG.md`, y `revision` en lo que ahora pida algo distinto.

## Traducirla

Repite la ruta del archivo dentro de `translations/<idioma>/` y escribe solo los textos. Lo que falte se muestra en el idioma original. `validator check` dice cuántos quedan. El nombre de una imagen no cuenta, porque suele ser el mismo: tradúcelo solo si dice algo más que el sistema, como `Debian 13 sin red`.

## Publicarla

1. Ejecuta `validator index .` cada vez que cambie algo.
2. Sube el catálogo a un repositorio público, por ejemplo de GitHub, con todos sus archivos, también `.gitattributes`: hace que sean iguales en todos los sistemas y coincidan con el índice.
3. Los alumnos vinculan la dirección de tu repositorio en **Catálogo**.

## Qué no puedes incluir

- Preguntas reales de examen, ni siquiera reescritas de memoria. Los acuerdos de los exámenes suelen prohibirlo.
- Sistemas o programas cuya licencia impide compartirlos. Usa una fuente `learner`, como se explica en [Sistemas que aporta el alumno](#sistemas-que-aporta-el-alumno).
- Contraseñas o claves privadas. Todo lo que hay en una certificación es público.
