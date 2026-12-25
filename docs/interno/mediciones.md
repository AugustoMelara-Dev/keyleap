# Mediciones de la ola 1

[EJECUTADO] en `windows-latest` (Windows Server 2025, sin GPU, 1920×1080). Los tiempos de un runner sirven para comparar; el número que se publica se mide también en la laptop de Augusto.

Corridas: [VS Code, Firefox y Explorador con ventana de 1024×720](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51190351630), [dibujo](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51188125110) y [lectura, clic y menús](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51189437526).

## Leer la ventana, en caliente

Página de prueba con 2744 elementos, 210 visibles. Carpeta `System32` en el Explorador.

| Cómo se pide | Edge p50 / p95 | Chrome p50 / p95 | Explorador p50 / p95 |
|---|---|---|---|
| Todo lo que se puede tocar, uno por uno | 665 / 684 ms | — | 98 / 99 ms |
| Solo lo visible, uno por uno | 114 / 127 ms | 138 / 142 ms | 97 / 99 ms |
| **Árbol visible en un solo viaje** | **55 / 60 ms** | **67 / 69 ms** | **71 / 72 ms** |

Las otras dos, con la misma petición (árbol visible en un solo viaje, seis propiedades y referencia):

| | p50 / p95 | Elementos leídos / tocables |
|---|---|---|
| VS Code | 41 / 44 ms | 494 / 84 |
| Firefox | 45 / 54 ms | 334 / 209 |

Firefox tarda entre 2 y 3 s la primera vez con la página de 2744 elementos. VS Code responde con su ventana completa entre 0.5 y 1.1 s después de la primera pregunta, y mientras arranca cambia su raíz: hay que pedirla de nuevo en cada lectura.

**Condición de salida de la ola 1:** pedía que al menos una de Explorador, Edge o VS Code bajara de 200 ms en caliente. Bajaron las tres, y las tres leen en menos de 100 ms.

**Decisión:** `BuildUpdatedCache` sobre la raíz, con `TreeScope_Subtree`, filtro `IsOffscreen = false`, seis propiedades y referencia completa. El tipo se filtra de nuestro lado: preguntar por 15 tipos cuesta hasta 15 consultas por elemento. Pedir seis propiedades en vez de dos cuesta menos de 3 ms.

## Las cuatro preguntas

**1. ¿Cómo se despierta Chromium y cuánto tarda?** Pedir el tipo o el nombre alcanza. La barra del navegador responde en unos 30 a 320 ms y la página completa entre 0.7 y 1.1 s después de la primera pregunta. Pasa una vez por sesión del navegador. La memoria privada no subió de forma visible: el arranque del navegador hace más ruido que esto.
*Consecuencia:* las etiquetas de la barra aparecen primero y las de la página se suman, sin cambiar las que ya se ven.

**2. ¿Cómo se capturan las teclas sin robar el foco?** Ventana con `WS_EX_NOACTIVATE` y `WH_KEYBOARD_LL` solo mientras hay etiquetas. Con eso siguieron abiertos el menú clásico del Bloc de notas, el de Edge y el del Explorador, y ninguna tecla llegó a la app.

**3. ¿Clic por patrón o por entrada simulada?** Entrada simulada, con comprobación antes. De 13 casos en Edge, el patrón falló en 2 (campo de texto y elemento que reacciona al puntero) y además **activó un botón tapado por otro elemento**, que un clic de verdad no toca.

**4. ¿Con qué se dibuja?** Ventana por capas (`UpdateLayeredWindow`).

| 300 etiquetas, pantalla completa | Ventana por capas | DirectComposition |
|---|---|---|
| Dibujar y entregar, p50 / p95 | 1.7 / 2.2 ms | 2.6 / 4.6 ms |
| Hasta que se compone, p50 / p95 | 15.6 / 31.8 ms | 15.5 / 28.9 ms |
| Memoria privada con etiquetas | 9.4 MB | 12.8 MB |
| Memoria que queda después | 1.5 MB | 4.8 MB |

## Comprobar antes del clic

Preguntar qué hay debajo de un punto cuesta de 1.3 a 2.4 ms, y releer un rectángulo 0.2 ms: se puede hacer siempre.

La comprobación contra el elemento leído coincide (el mismo o uno de adentro) en 38 de 43 casos en Edge, 39 de 43 en VS Code, 40 de 42 en Firefox y 49 de 50 en el Explorador. Los que no coinciden son los tres botones de la ventana, que contesta el marco y no la app, y enlaces tapados por el borde o por otra cosa. Para los del marco hace falta comparar también tipo y rectángulo; para los tapados, no hacer clic es lo correcto.

## Ola 2 · La app en un escritorio real

[EJECUTADO] https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51202234021, Windows Server 2025, `driver.exe evidence 1000`.

| Qué | Resultado |
|---|---|
| Activaciones seguidas | 1 000, todas en su botón, ninguna tecla perdida, 230 s |
| Memoria privada en reposo, recién abierta | 2.2 MB |
| Memoria privada en cada décima parte del recorrido, en KB | 3420, 3612, 4368, 3896, 3988, 3780, 4280, 3996, 4280, 4248 |
| Del atajo a 65 etiquetas, ventana clásica de Win32 | p50 103 ms, p95 120 ms, 40 veces |
| `Esc` con la app de abajo colgada | 1 ms |
| Se rinde sola con una app colgada | 1.7 s |
| `keyleap.exe` | 343 KB (corrida 51194378396) |

Las propiedades del núcleo pasaron con 100 000 casos cada una en 74 s: `PROPERTY_CASES=100000 PROPTEST_CASES=100000 cargo test --release -p keyleap-core`, 59 pruebas.

## Ola 4 · Con la versión de hoy

[EJECUTADO] el 25 de diciembre de 2026.

| Qué | Resultado | Dónde |
|---|---|---|
| Del atajo a las etiquetas, 95 % de las veces: Explorador / Edge con 300 enlaces / VS Code | 121 / 76 / 70 ms | [matrix 51717726958](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51717726958) |
| Lo mismo en las tres corridas anteriores, que caen en máquinas más o menos rápidas | 105 a 162 / 116 a 130 / 47 a 74 ms | 51713123779, 51714220701 y 51716054058 |
| Encontrado contra la lista hecha a mano | Explorador 68 de 71, VS Code 65 de 68, el resto completo | la misma |
| Clics de verdad en las apps de prueba | 144 de 144 | la misma |
| Mil clics seguidos | 1 000 en su botón, ninguna tecla perdida, 285 s | [windows 51717727034](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51717727034) |
| Memoria privada en ese recorrido, en KB | 3708, 3916, 3632, 3996, 3956, 3900, 4460, 4432, 4432, 4400 | la misma |
| En reposo | 1.8 MB, 0 a 15.6 ms de procesador en 10 s (15.6 ms es el paso mínimo del reloj de Windows) | la misma y package 51717727037 |
| `keyleap.exe` / `keyleap-settings.exe` | 659 KB / 519 KB | windows 51717727034 |
| De presionar la tecla de instalar a la app andando | 0.9 s en x64, 3.1 s en ARM64 | package 51717727037 |

Una corrida de esa mañana, la 51714220701, encontró un clic que llegó a lo que tapaba un botón a medias en Edge. Se arregló, y la prueba nueva lo repite 8 veces en Edge y en Chrome.

Las propiedades del núcleo pasaron con 100 000 casos cada una: 120 pruebas, 0 fallas, 220 s.

Líneas de producto: 11 444 en `crates/*/src`, sin pruebas ni lo generado.
