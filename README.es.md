<div align="center">

# Snipzy

**Una pequeña herramienta de capturas de pantalla para Windows. Captura cualquier parte de la
pantalla y añade al instante texto, formas, flechas, trazos, números de paso y pixelado.**

[English](README.md) · [Bahasa Indonesia](README.id.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · **Español**

[![Descargar para Windows](https://img.shields.io/badge/Descargar-Windows%2010%2F11%20%28x64%29-0078D4?style=for-the-badge)](https://github.com/LeonFernandoWijaya/snipzy/releases/latest/download/snipzy-windows-x64.exe)

[![Última versión](https://img.shields.io/github/v/release/LeonFernandoWijaya/snipzy?sort=semver)](https://github.com/LeonFernandoWijaya/snipzy/releases/latest)
[![CI](https://github.com/LeonFernandoWijaya/snipzy/actions/workflows/ci.yml/badge.svg)](https://github.com/LeonFernandoWijaya/snipzy/actions/workflows/ci.yml)
[![Licencia: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
![Plataforma: Windows](https://img.shields.io/badge/platform-Windows-0078D4)

</div>

> Por ahora, la interfaz está en inglés e indonesio. Los nombres de los botones de esta página
> son los de la interfaz en inglés.

## Por qué Snipzy

- **Ligera.** Un único `.exe` portátil de alrededor de 1 MB. Sin instalador, sin runtime y sin
  servicio en segundo plano. No usa CPU mientras espera.
- **Edita justo después de capturar.** Al soltar el ratón se abre el editor y la imagen ya está
  en el portapapeles.
- **Privada.** Funciona totalmente sin conexión: sin acceso a la red, sin telemetría y sin
  cuenta.
- **Encaja con Windows.** Aspecto de vidrio esmerilado que sigue tu tema, color de énfasis,
  fuente, escala de pantalla y tamaño de texto. Se puede usar con el teclado y con lectores de
  pantalla.

## Funciones

| Herramienta                              | Qué hace                                                                                    |
| ---------------------------------------- | ------------------------------------------------------------------------------------------- |
| **Seleccionar** (Select)                 | Selecciona, mueve y cambia el tamaño de cualquier anotación, o cambia su estilo después     |
| **Lápiz** (Pen)                          | Dibujo a mano alzada con trazos suavizados                                                  |
| **Resaltador** (Highlighter)             | Marcador ancho y translúcido, con su propio color y grosor                                  |
| **Texto** (Text)                         | Escribe directamente sobre la imagen. Admite varias líneas, emoji y métodos de entrada (IME) |
| **Formas** (Shapes)                      | Rectángulo, rectángulo redondeado, elipse, triángulo, triángulo rectángulo, rombo, paralelogramo, pentágono, hexágono, octógono, estrella y bocadillo. Solo contorno, relleno suave o relleno sólido, con línea continua o discontinua |
| **Línea y flecha** (Line and arrow)      | Línea simple, flecha o flecha doble, continua o discontinua                                 |
| **Número de paso** (Step number)         | Círculos numerados (1, 2, 3…) para guías paso a paso. El número aumenta solo                |
| **Pixelar** (Pixelate)                   | Oculta contraseñas y datos personales. Los píxeles originales no se conservan en la imagen copiada o guardada |
| **Borrador** (Eraser)                    | Haz clic o arrastra sobre las anotaciones para borrarlas                                    |

Todas las herramientas comparten 8 colores predefinidos más un selector de color libre,
5 grosores de línea y hasta 200 pasos para deshacer. Snipzy recuerda la última herramienta y
el último estilo que usaste.

Captura un área, una ventana o la pantalla completa. Cópiala al portapapeles o guárdala como PNG.

## Instalación

1. [Descarga `snipzy-windows-x64.exe`](https://github.com/LeonFernandoWijaya/snipzy/releases/latest/download/snipzy-windows-x64.exe).
2. Guárdalo en una carpeta en la que solo tú puedas escribir, por ejemplo
   `%LOCALAPPDATA%\Programs\Snipzy`.
3. Haz doble clic para abrirlo. Para que se inicie con Windows, haz clic derecho en su icono de
   la bandeja y elige **Start with Windows**.

> [!NOTE]
> El `.exe` todavía no tiene firma de código, así que Windows SmartScreen puede mostrar
> "Windows protegió su PC". Elige **Más información** y luego **Ejecutar de todas formas**. Para
> comprobar el archivo, compara su hash con el archivo `.sha256` de la
> [página de la versión](https://github.com/LeonFernandoWijaya/snipzy/releases/latest):
>
> ```powershell
> Get-FileHash .\snipzy-windows-x64.exe -Algorithm SHA256
> ```

**Requisitos:** Windows 10 u 11 de 64 bits. El efecto de vidrio necesita Windows 11 22H2 o
posterior. En versiones anteriores el fondo es sólido.

## Cómo se usa

1. Pulsa <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> desde cualquier aplicación, o haz clic en
   **New**.
2. Arrastra para seleccionar un área, haz clic en una ventana o pulsa <kbd>Enter</kbd> para la
   pantalla completa.
3. El editor se abre solo y la captura ya está copiada.
4. Elige una herramienta y marca la imagen. La segunda fila de la barra de herramientas muestra
   las opciones de la herramienta actual o de la anotación seleccionada.
5. Haz clic en **Copy** o **Save**.

### Se queda en la bandeja

Al cerrar la ventana, Snipzy sigue en el área de notificación (bandeja del sistema), así que
<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> sigue funcionando desde cualquier aplicación. Las
anotaciones sin guardar también se conservan. Haz clic derecho en el icono de la bandeja para
hacer una captura, abrir Snipzy, activar o desactivar **Start with Windows**, o salir con
**Quit**.

### Atajos de teclado

| Teclas                                                                 | Acción                                          |
| ---------------------------------------------------------------------- | ----------------------------------------------- |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd>                            | Hacer una captura desde cualquier aplicación    |
| <kbd>Ctrl</kbd>+<kbd>N</kbd>                                           | Nueva captura                                   |
| <kbd>V</kbd> <kbd>P</kbd> <kbd>H</kbd> <kbd>T</kbd> <kbd>R</kbd> <kbd>A</kbd> <kbd>N</kbd> <kbd>B</kbd> <kbd>E</kbd> | Seleccionar, Lápiz, Resaltador, Texto, Formas, Línea y flecha, Número de paso, Pixelar, Borrador |
| <kbd>Shift</kbd> mientras dibujas                                      | Lados iguales en formas, pasos de 45° en líneas |
| <kbd>Ctrl</kbd>+<kbd>C</kbd> / <kbd>Ctrl</kbd>+<kbd>S</kbd>            | Copiar / guardar la imagen                      |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd>            | Deshacer / rehacer                              |
| <kbd>Supr</kbd>                                                        | Borrar la anotación seleccionada                |
| Flechas, <kbd>Shift</kbd>+flechas                                      | Mover la anotación seleccionada 1 px o 10 px    |
| <kbd>Enter</kbd> o <kbd>F2</kbd>                                       | Editar el texto seleccionado                    |
| <kbd>Esc</kbd> o <kbd>Ctrl</kbd>+<kbd>Enter</kbd>                      | Terminar de escribir (<kbd>Enter</kbd> añade una línea) |
| <kbd>Tab</kbd> y luego <kbd>Enter</kbd> (al capturar)                  | Elegir una ventana con el teclado               |

### Línea de comandos

| Opción   | Qué hace                                                                  |
| -------- | ------------------------------------------------------------------------- |
| `--snip` | Empieza a capturar de inmediato. Útil para la tecla de un acceso directo  |
| `--tray` | Se inicia en silencio en la bandeja. Lo usa **Start with Windows**        |

Si Snipzy ya está abierto, una segunda ejecución le pasa la orden a esa instancia.

## Privacidad y datos

Snipzy nunca se conecta a internet. Las capturas solo están en memoria hasta que las copias o
las guardas. No hay archivos temporales ni historial. Los registros no contienen imágenes ni
texto.

| Qué                          | Dónde                                                                   |
| ---------------------------- | ----------------------------------------------------------------------- |
| Configuración                | `%APPDATA%\Snipzy\config\settings.json`                                 |
| Registros (se guardan 7 días) | `%LOCALAPPDATA%\Snipzy\data\logs`                                      |
| Inicio con Windows           | Valor `Snipzy` en `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, solo si está activado |

La interfaz aparece en indonesio si Windows está en indonesio y en inglés en los demás casos.
Para cambiarlo, sal de Snipzy y pon `"language"` en `settings.json` a `"en"` o `"id"`.

**Para desinstalar:** desactiva **Start with Windows**, elige **Quit** en el menú de la bandeja
y borra `snipzy.exe` y las carpetas `%APPDATA%\Snipzy` y `%LOCALAPPDATA%\Snipzy`.

## Compilar desde el código fuente

La versión de Rust está fijada en `rust-toolchain.toml` y `rustup` la instala automáticamente.

**En Windows**, con [rustup](https://rustup.rs) y Visual Studio Build Tools (carga de trabajo
_Desktop development with C++_):

```powershell
cargo run                                   # versión de desarrollo
cargo test --workspace
cargo build --release --package snipzy      # resultado: target\release\snipzy.exe
```

**En macOS o Linux**, compila de forma cruzada con Docker:

```bash
docker run --rm -v "$PWD":/src -w /src rust:1.100.1-slim-trixie sh -c '
  apt-get update -qq && apt-get install -y -qq gcc-mingw-w64-x86-64 &&
  rustup target add x86_64-pc-windows-gnu &&
  cargo build --release --package snipzy --target x86_64-pc-windows-gnu --locked &&
  mkdir -p dist && cp target/x86_64-pc-windows-gnu/release/snipzy.exe dist/'
```

Antes de enviar un cambio, ejecuta:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

La estructura del proyecto, la documentación de diseño y el proceso de publicación están en el
[README en inglés](README.md#build-from-source).

## Contribuir

Los informes de errores y las pull requests son bienvenidos. Indica tu versión de Windows y los
pasos para reproducir el problema. Cualquier texto nuevo de la interfaz debe añadirse tanto a
`crates/ui/locales/en.txt` como a `crates/ui/locales/id.txt`.

## Licencia

[MIT](LICENSE) © 2026 Leon Fernando Wijaya
