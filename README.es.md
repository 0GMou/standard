<div align="center">

<picture>
  <source media="(max-width: 600px)" srcset="https://raw.githubusercontent.com/0GMou/platform/main/docs/images/standard-small.es.svg">
  <img src="https://raw.githubusercontent.com/0GMou/platform/main/docs/images/standard.es.svg" alt="El estándar para aprender haciendo. Un curso completo, con su teoría, sus laboratorios y sus exámenes, en archivos de texto" width="100%">
</picture>
<br><br>

Sin programar, y para cualquier aplicación que quiera leerlo.

**[Guía del autor](author-kit/guide.es.md)** · [Validador](#validador) · [Formato](docs/format.md) · [Referencia](docs/reference.md) · [La aplicación](https://github.com/0GMou/platform/blob/main/README.es.md) · [English](README.md)

</div>

## Así se escribe un ejercicio

Tú dices qué hay que conseguir y cómo se comprueba. La aplicación crea la máquina, elige los datos de cada intento y corrige.

```toml
title = "Crear un usuario"
minutes = 5
statement = "Crea el usuario `{{var.user}}`, con carpeta personal, y añádelo al grupo `{{var.team}}`."
hints = ["`useradd` crea usuarios.", "Su opción `-m` crea la carpeta personal, y `-G` añade grupos."]

[[objectives]]
id = "exists"
title = "El usuario {{var.user}} existe"
checks = [{ kind = "user", name = "{{var.user}}" }]

[[objectives]]
id = "in-group"
title = "Pertenece al grupo {{var.team}}"
checks = [{ kind = "user", name = "{{var.user}}", groups = ["{{var.team}}"] }]
```

`user` y `team` son variables: tú dices entre qué valores se elige, y cada laboratorio recibe los suyos. El [ejemplo completo](author-kit/example) tiene además teoría, preguntas, un laboratorio, un simulacro y una traducción.

## Qué puede tener una certificación

- **Teoría y preguntas:** lecciones con vídeos y archivos, y preguntas de opciones, de ordenar, de completar o sobre una imagen.
- **Laboratorios:** máquinas virtuales, contenedores, equipos de red o la propia cuenta del alumno en una nube, con sus redes y sus requisitos mínimos.
- **Correcciones:** por cómo queda el laboratorio, también tras reiniciarlo, por los programas usados, o por lo que el alumno averigua y escribe.
- **Simulacros:** con tiempo, partes, nota para aprobar, material permitido y sin internet.
- **Traducciones:** una carpeta por idioma. Lo que falta se ve en el idioma original.

## Documentación

| Para | Lee |
| --- | --- |
| Crear una certificación, a mano o con una IA | [Guía del autor](author-kit/guide.es.md) |
| Entender qué significa cada cosa | [Formato](docs/format.md), en inglés |
| Buscar una clave o un error | [Referencia](docs/reference.md), en inglés |
| Hacer compatible otra aplicación | [Pruebas de conformidad](conformance/README.md) y [JSON Schemas](schemas), en inglés |

## Validador

Revisa una certificación sin instalar la aplicación, e indica el archivo y la línea de cada problema. Descarga la [última versión](https://github.com/0GMou/standard/releases/latest): el programa está dentro de `validator-windows-x86-64.zip` o `validator-linux-x86-64.tar.gz`.

Se usa así:

```sh
validator new mi-certificacion --example         # crea una con un ejemplo de todo
validator check mi-certificacion --language es   # la revisa
validator guide --language es                    # muestra la guía completa
```

Para revisar un repositorio de GitHub en cada cambio, añade este paso a un workflow, después de `actions/checkout`:

```yaml
- uses: 0GMou/standard@main
```

## Desarrollo

La estructura de los archivos está solo en `schemas/`. De ahí salen el validador, los valores por defecto, las traducciones y la referencia. En `src/` están las reglas que un esquema no puede expresar, y en `crates/schema/` una librería, que no sabe nada de certificaciones, que comprueba un valor con un esquema.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run -- reference > docs/reference.md   # al cambiar un esquema o un mensaje
```

Una regla nueva necesita un caso en [conformance/invalid](conformance/README.md#adding-a-case).

## Contribuir y seguridad

Consulta las [normas de contribución](https://github.com/0GMou/platform/blob/main/CONTRIBUTING.md) y la [política de seguridad](https://github.com/0GMou/platform/blob/main/SECURITY.md), comunes a todo el proyecto. Quien contribuye cede los derechos sobre lo que aporta, con [un acuerdo](https://github.com/0GMou/platform/blob/main/AGREEMENT.es.md) que se firma en la propia pull request.

## Licencia

[Apache License 2.0](LICENSE).
