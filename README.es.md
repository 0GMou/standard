# Estándar

[English](README.md)

El formato abierto para describir una certificación (un curso completo) con archivos de texto, sin programar. La [aplicación](https://github.com/0GMou/platform) lo lee, y cualquier otra aplicación puede adoptarlo.

**Estado:** versión 0.3 del formato, que lee la versión 1.0 del validador. También lee lo escrito para la 0.2.

| Para | Lee |
| --- | --- |
| Crear una certificación, a mano o con una IA | [Guía del autor](author-kit/guide.es.md) |
| Entender qué significa cada cosa | [Formato](docs/format.md), en inglés |
| Buscar una clave o un error | [Referencia](docs/reference.md), en inglés |
| Hacer compatible otra aplicación | [Pruebas de conformidad](conformance/README.md) y [JSON Schemas](schemas), en inglés |

## Validador

Revisa una certificación sin instalar la aplicación, e indica el archivo y la línea de cada problema. Descarga la [última versión](https://github.com/0GMou/standard/releases/latest): el programa está dentro de `validator-windows-x86-64.zip` o `validator-linux-x86-64.tar.gz`.

También se compila con una sola orden, que lo deja disponible en cualquier terminal. Requiere [Rust](https://www.rust-lang.org/tools/install) 1.88 o posterior. En Windows también hacen falta las Build Tools de Visual Studio, que ofrece el instalador de Rust; en Debian y Ubuntu, `sudo apt install build-essential`.

```sh
cargo install --locked --git https://github.com/0GMou/standard
```

Para actualizarlo, repite la orden. Se usa así:

```sh
validator new mi-certificacion --example         # crea una con un ejemplo de todo
validator check mi-certificacion --language es   # la revisa
validator guide --language es                    # muestra la guía completa
```

Para revisar un repositorio de GitHub en cada cambio, añade este paso a un workflow, después de `actions/checkout`:

```yaml
- uses: 0GMou/standard@v1.0.0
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

Consulta las [normas de contribución](https://github.com/0GMou/platform/blob/main/CONTRIBUTING.md) y la [política de seguridad](https://github.com/0GMou/platform/blob/main/SECURITY.md), comunes a los cuatro repositorios del proyecto.

## Licencia

[Apache License 2.0](LICENSE).
