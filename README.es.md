<h1 align="center">Keyleap</h1>

<p align="center"><b>Cada botón tiene su letra. La escribís y hacés clic.</b></p>

<p align="center"><img src="docs/media/keyleap.gif" width="960" alt="Aparecen etiquetas sobre los botones de una carpeta. Con dos letras se hace clic en uno y las etiquetas se van."></p>

<p align="center"><a href="https://augustomelara-dev.github.io/keyleap/es/">Probalo en tu navegador</a> · <a href="https://github.com/AugustoMelara-Dev/keyleap/releases/latest">Descargar para Windows</a> · <a href="README.md">English</a></p>

Presionás `Alt+.` y sobre todo lo que se puede tocar en la ventana aparece una tecla chiquita con una o dos letras. Las escribís y se hace el clic. Tus manos no salieron del teclado.

## Instalar

```powershell
winget install AugustoMelara.Keyleap
```

O descargá el instalador de [Releases](https://github.com/AugustoMelara-Dev/keyleap/releases/latest). Funciona desde Windows 10 (1809), en x64 y ARM64, no pide administrador y se desinstala desde **Configuración → Aplicaciones** sin dejar nada. En el mismo lugar hay una versión portable.

En el instalador, presioná `K` o `Enter`. Después Keyleap se abre y te enseña las teclas con tres clics. Desde ahí espera al lado del reloj.

**Windows te va a advertir.** Keyleap todavía no tiene firma, así que Windows dice que no sabe quién lo hizo. Elegí **Más información** y después **Ejecutar de todas formas**, o [compilalo vos](CONTRIBUTING.md) (guía en inglés). Cada versión trae sus sumas SHA-256 y el registro de cómo se compiló.

## Teclas

| Presionás | Qué pasa |
|---|---|
| `Alt+.` | Etiquetas en la ventana que estás usando |
| `Alt+Shift+.` | Etiquetas en todas las ventanas y la barra de tareas, en todos los monitores |
| `Alt+,` | Una cuadrícula que llega a cualquier punto, para juegos, mapas y programas viejos. Escribís las letras de un cuadro para agrandarlo, y `Enter` hace clic en su centro |
| `Alt+-` | Desplazar. Si hay varios paneles, escribís las letras de uno. `J` o `↓` baja, `K` o `↑` sube y `Esc` termina |

Con las etiquetas en pantalla:

| Presionás | Qué pasa |
|---|---|
| Las letras, sin mayúsculas | Clic |
| `Shift` + la última letra | Clic derecho |
| `Alt` + la última letra | Doble clic |
| `Ctrl` + la última letra | Clic central |
| `Ctrl+Shift` + la última letra | Solo mover el puntero |
| `Espacio` | Buscar por nombre: escribís una parte y presionás `Enter` |
| `Tab` | Seguir haciendo clic: las etiquetas vuelven después de cada uno |
| `Esc` | Cerrar, siempre |

Los atajos se pueden cambiar, igual que las letras, el tamaño y los colores de las etiquetas: clic derecho en el ícono al lado del reloj y **Ajustes**.

## Hace clic en lo que mostraba la letra, o no hace clic

Un clic en el lugar equivocado puede borrar un archivo o mandar un mensaje. Antes de cada clic, Keyleap comprueba que el botón siga ahí, que sea el mismo y que nada lo tape. Si la ventana se movió, el botón ya no está o algo lo cubre, cancela y te avisa.

## Tu teclado

Un programa que lee tus teclas tiene que dar explicaciones.

- Las lee **solo mientras hay letras en pantalla**. El resto del tiempo, Windows solo le avisa cuando presionás uno de sus atajos.
- No abre conexiones de red. No hay código para eso.
- Nunca guarda lo que escribís ni los nombres de los botones de otros programas.

[SECURITY.md](SECURITY.md) (en inglés) dice en qué archivo se comprueba cada cosa.

## Dónde funciona

Le pregunta a cada programa por sus botones con UI Automation, igual que los lectores de pantalla. En [compatibilidad](docs/compatibility.md) (en inglés) están los resultados en el Explorador, la barra de tareas, el Bloc de notas, Terminal, VS Code, Edge, Chrome, Firefox y ventanas de prueba de todo tipo, con sus tiempos y sus fallas.

Lo que no puede hacer:

- Clic en programas abiertos como administrador. Windows no lo permite sin firma, y Keyleap te lo dice.
- Ver adentro de juegos, mapas y programas que no informan lo que tienen. Para esos está la cuadrícula.

## Otras herramientas

Hay varias muy buenas, y puede que otra te sirva más.

| | Elegila si |
|---|---|
| [Homerow](https://www.homerow.app) | Usás Mac. Es la referencia en esto |
| [Neru](https://github.com/y3owk1n/neru) | Querés una sola herramienta abierta para Mac, Linux y Windows y te gusta configurar con texto |
| [mousemaster](https://github.com/petoncle/mousemaster) | Querés hacer todo lo del mouse con el teclado y definir cada tecla |
| [Neverclick](https://www.neverclick.com) | Tus programas no informan sus botones: esta mira la pantalla |
| [Mouseless](https://mouseless.click) | Preferís una cuadrícula antes que etiquetas |
| [Fluent Search](https://fluentsearch.net) | También querés un lanzador y un buscador de archivos |
| **Keyleap** | Querés etiquetas bien terminadas, sin configurar nada y con código que podés leer |

## Ayudar

Contar en qué programa falla ayuda mucho: [abrí un issue](https://github.com/AugustoMelara-Dev/keyleap/issues/new/choose), en español si querés. Para compilarlo o cambiarlo está [CONTRIBUTING.md](CONTRIBUTING.md), y lo que viene, en [ROADMAP.md](ROADMAP.md).

[Licencia MIT](LICENSE). Las letras son [Atkinson Hyperlegible](https://www.brailleinstitute.org/freefont/), del Braille Institute, con licencia SIL Open Font.
