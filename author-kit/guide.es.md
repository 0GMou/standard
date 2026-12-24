# Guía del autor

[English](guide.md)

Cómo crear una certificación: un curso completo con teoría, preguntas, práctica y simulacros. No hace falta programar. Escribes archivos de texto, y el validador dice qué está mal y en qué línea.

## Empezar

1. Descarga `validator` de la [página de versiones](https://github.com/0GMou/standard/releases). Descomprímelo en la carpeta en la que vayas a trabajar y abre ahí una terminal. En los ejemplos, escribe `.\validator` en PowerShell y `./validator` en Linux.
2. Crea la certificación. El nombre de la carpeta es su id, en minúsculas y con guiones:

   ```sh
   validator new mi-certificacion
   ```

3. Edita los archivos con cualquier editor de texto. Cambia `language = "en"` por `language = "es"` si la escribes en español.
4. Compruébala cuando quieras:

   ```sh
   validator check mi-certificacion --language es
   ```

## Crearla con una IA

Dale a la IA estos tres archivos y tu petición:

- esta guía;
- el [formato](../docs/format.md);
- la [referencia](../docs/reference.md).

Después ejecuta `validator check` y pásale los errores hasta que no quede ninguno. El validador revisa la forma, no el contenido: **alguien que conozca el tema debe revisar las respuestas y probar cada ejercicio**.

Reglas útiles para añadir a tu petición:

> Sigue solo el formato, la referencia y la guía. No inventes claves. Escribe preguntas originales: nunca preguntas reales de examen, ni siquiera de memoria. Si no conoces un dato, una dirección de descarga o una huella, dilo en vez de inventarlo. Entrega cada archivo con su ruta completa.

## Orden de trabajo

1. **Bloques**, en `certification.toml`: los temas.
2. **Teoría**, en `lessons/`: un `.toml` con el bloque y el título, y un `.md` con el texto.
3. **Preguntas**, en `questions/`.
4. **Práctica**: primero la imagen y después el laboratorio, las variables, el escenario y los ejercicios.
5. **Simulacros**, en `exams/`: reutilizan las preguntas y los ejercicios que ya tienes.

Cada parte es opcional. Una certificación que solo tiene preguntas es válida, y la aplicación solo muestra lo que hay.

## Un ejercicio completo

Son cinco archivos pequeños. Los cuatro primeros se escriben una vez y sirven para todos los ejercicios.

`images/linux.toml` dice qué sistema usar y de dónde se descarga:

```toml
title = "Linux de ejemplo"
os = "linux"
architecture = "x86-64"
initialization = "cloud-init"

[[sources]]
kind = "disk"
providers = ["hyper-v", "kvm"]
url = "https://example.com/linux-1.0.qcow2"
format = "qcow2"
checksum = "sha256:<64 caracteres que publica quien hace el sistema>"
size-mib = 300
```

`labs/one-server.toml` dice qué máquinas hacen falta:

```toml
title = "Un servidor"

[[machines]]
id = "server"
image = "linux"
cpus = { minimum = 1, ideal = 2 }
memory-mib = { minimum = 512, ideal = 1024 }
disk-gib = 10
```

`variables/people.toml` dice qué cambia cada vez:

```toml
[team]
type = "choice"
values = ["ventas", "soporte", "diseno"]

[user]
type = "choice"
values = ["ana", "luis", "marta"]
```

`scenarios/office.toml` une el laboratorio y las variables:

```toml
title = "Oficina"
lab = "one-server"
variables = ["people"]
```

`exercises/create-user.toml` es el ejercicio:

```toml
block = "users"
title = "Crear un usuario"
scenario = "office"
statement = "Crea el usuario `{{var.user}}` y añádelo al grupo `{{var.team}}`, que ya existe."
hints = ["`useradd` crea usuarios.", "Su opción `-G` añade grupos."]
solution = "Ejecuta `sudo useradd -m -G {{var.team}} {{var.user}}`."

# Lo que debe existir antes de empezar.
[[prepare]]
run = "groupadd --force {{var.team}}"

# Cómo lo resuelve la aplicación si el alumno se lo salta y otro ejercicio lo necesita.
[[solve]]
run = "useradd -m -G {{var.team}} {{var.user}}"

[[objectives]]
id = "user-exists"
title = "El usuario {{var.user}} existe"
checks = [{ kind = "user", name = "{{var.user}}" }]

[[objectives]]
id = "in-group"
title = "Pertenece al grupo {{var.team}}"
checks = [{ kind = "user", name = "{{var.user}}", groups = ["{{var.team}}"] }]
```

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

Un catálogo es un repositorio público con esta forma:

```
catalog.toml
index.json
certifications/
  mi-certificacion/
```

Escribe `catalog.toml`:

```toml
standard = "0.2"
language = "es"
title = "Mi catálogo"
description = "Lo que ofrece."
```

Y genera el índice cada vez que cambie algo:

```sh
validator index .
```

Añade un archivo `.gitattributes` con la línea `* text=auto eol=lf`, para que los archivos sean iguales en todos los sistemas y coincidan con el índice.

Los alumnos añaden la dirección de tu repositorio en la aplicación.

## Qué no puedes incluir

- Preguntas reales de examen, ni siquiera reescritas de memoria. Los acuerdos de los exámenes suelen prohibirlo.
- Sistemas o programas cuya licencia impide compartirlos. Usa una fuente `learner`, que indica al alumno dónde conseguirlos.
- Contraseñas o claves privadas. Todo lo que hay en una certificación es público.
