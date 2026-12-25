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
| Del atajo a las etiquetas, 95 % de las veces: Explorador / Edge con 300 enlaces / VS Code | 72 / 128 / 65 ms | [matrix 51727605175](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51727605175) |
| Lo mismo en las cuatro corridas anteriores, que caen en máquinas más o menos rápidas | 103 a 117 / 95 a 150 / 48 a 64 ms | 51723936523, 51724990543, 51725694095 y 51726734322 |
| Encontrado contra la lista hecha a mano | Explorador 68 de 71, VS Code 65 de 68, el resto completo | la misma |
| Clics de verdad en las apps de prueba | 144 de 144 | la misma |
| Páginas que cambian debajo de la etiqueta | 14 casos en cada navegador, ninguno cayó mal | la misma |
| Mil clics seguidos | 1 000 en su botón, ninguna tecla perdida, 290 s | [windows 51727605181](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51727605181) |
| Memoria privada en ese recorrido, en KB | 3816, 3868, 4424, 4024, 4512, 4436, 4508, 4392, 4476, 4080 | la misma |
| En reposo | 1.7 MB; 0 a 15.6 ms de procesador en 10 s (15.6 ms es el paso mínimo del reloj de Windows). Una vez, en ARM64, fueron 31 ms | la misma, y las corridas de package |
| `keyleap.exe` / `keyleap-settings.exe` | 673 KB / 519 KB | la misma |
| De presionar la tecla de instalar a la app andando | 1.0 s en x64 | [package 51727605150](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51727605150) |
| De abrir el instalador al primer clic en el Bloc de notas, con la práctica en el medio | 12 s, hechos por un programa que siguió el README | package 51725694113 |

Tres corridas de ese día encontraron clics que caían mal: 51714220701 (algo a medias encima, en Edge), 51720016421 (una tarjeta que pasa a ser otra) y 51724990543 (una lista que sube un lugar, y un botón adentro de una lista desplegable). Los tres casos se arreglaron y quedaron como pruebas en los tres navegadores.

Las propiedades del núcleo pasaron con 100 000 casos cada una: 130 pruebas, 0 fallas, 213 s.

La misma tarde, ya con el nombre nuevo y las barras alineadas: 95 % de las veces, Explorador 90, Edge 72, Edge con 300 enlaces 114, Chrome 52, Firefox 30, VS Code 45, Bloc de notas 27 y barra de tareas 46 ms ([matrix 51733091474](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51733091474)). Mil clics, todos en su botón y sin perder teclas, en 261 s; memoria en KB: 3756, 3844, 3780, 4568, 3984, 4480, 4460, 4280, 4252, 4596 ([windows 51733091523](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51733091523)).

Líneas de producto en `crates/*/src`, sin pruebas ni lo generado: 10 473 de código, 12 587 con comentarios y renglones vacíos.

## Dónde se va el tiempo de una lectura

[EJECUTADO] el 25 de diciembre de 2026, matrix [51746874163](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51746874163), en la misma máquina para cada columna. Mitad de las veces, en milisegundos.

| Qué se pide de una vez | Explorador | Edge | Edge, 300 enlaces | VS Code |
|---|---|---|---|---|
| Como hoy: nueve propiedades y referencia | 92.6 | 32.7 | 83.3 | 22.9 |
| Solo tipo y lugar | 81.2 | 28.1 | 67.8 | 19.6 |
| Sin referencias | 93.4 | 28.8 | 67.9 | 20.1 |
| Solo lo que el programa llama control | 88.2 | 25.0 | 52.0 | 19.1 |

- Lo que hace la app con la respuesta toma unos 2 ms en el Explorador y entre 9 y 16 con 300 enlaces. El resto es el otro programa.
- Leer solo los controles es lo único que ahorra de verdad, y se descartó: se pierde el texto que distingue dos cosas con el mismo nombre, y un clic llegó a otra.
- En Edge se comprueban unos diez botones que informa y no muestra, de 1.8 a 2.5 ms cada uno. Pedir solo el lugar en cada comprobación no bajó nada (51751077244).
- Las máquinas cambian más que el código: el p95 del Explorador fue de 74 a 170 ms en las cinco últimas corridas.
