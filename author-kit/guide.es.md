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

- **Pide el disco, no la ISO.** Una ISO es el instalador: no arranca un laboratorio. El disco (`.qcow2`, `.vhdx`, `.vhd` o `.raw`) ya tiene el sistema instalado. Los fabricantes suelen publicarlo para máquinas virtuales o para la nube, con cloud-init.
- **`admitted` es opcional.** Con esa lista, la aplicación calcula el SHA-256 del archivo y solo admite los que estén en ella. Añade una línea por cada archivo que hayas probado, y otra cuando el fabricante publique uno nuevo. Sin la lista, se admite cualquier disco.
- **Copia la huella de la página oficial**, y comprueba que es la del disco y no la de la ISO.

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
