# Mediciones de la ola 1

[EJECUTADO] en `windows-latest` (Windows Server 2025, sin GPU, 1920×1080). Los tiempos de un runner sirven para comparar; el número que se publica se mide también en la laptop de Augusto.

Corridas: [dibujo](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51188125110) y [lectura, clic y menús](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51189437526).

## Leer la ventana, en caliente

Página de prueba con 2744 elementos, 210 visibles. Carpeta `System32` en el Explorador.

| Cómo se pide | Edge p50 / p95 | Chrome p50 / p95 | Explorador p50 / p95 |
|---|---|---|---|
| Todo lo que se puede tocar, uno por uno | 665 / 684 ms | — | 98 / 99 ms |
| Solo lo visible, uno por uno | 114 / 127 ms | 138 / 142 ms | 97 / 99 ms |
| **Árbol visible en un solo viaje** | **55 / 60 ms** | **67 / 69 ms** | **71 / 72 ms** |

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
