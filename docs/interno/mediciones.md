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
