# Decisiones

| Fecha | Decisión | Por qué |
|---|---|---|
| 2026-12-22 | `scripts/verify` corre las puertas en paralelo, cada una con su `CARGO_TARGET_DIR` | El candado de compilación de cargo las hacía esperar en fila |
| 2026-12-22 | `windows` 0.101 (oficial de Microsoft) y no el crate `uiautomation` | Una dependencia menos y control total de qué se pide en cada `CacheRequest` |
| 2026-12-22 | El programa de prueba comprueba cada clic preguntándole a Windows (ventana maximizada, menú abierto), no confiando en `SendInput` | Es la regla central aplicada a las pruebas |
| 2026-12-22 | Las cinco capturas privadas no se copian ni se describen en el repo | Pedido de Augusto |
| 2026-12-22 | Leer el árbol visible en un solo viaje (`BuildUpdatedCache`) | Edge pasó de 684 a 60 ms en el p95. Números en `mediciones.md` |
| 2026-12-22 | Clic por entrada simulada, comprobando antes qué hay debajo del punto | El clic por patrón activa botones tapados y falla en campos de texto |
| 2026-12-22 | Ventana por capas para dibujar, no DirectComposition | Más rápida, menos memoria y no deja nada cargado al cerrarse |
| 2026-12-22 | La sesión corre dentro del mismo hilo que la captura de teclado | Al escribir la última letra la captura se apaga en ese instante; con dos hilos se perdería la tecla siguiente |
| 2026-12-22 | Si seguís apretando la última letra, sus repeticiones se siguen tragando hasta soltarla (1.5 s como máximo) | Sin eso, «sssss» aparecería escrito en la app de abajo. Ninguna tecla nueva se captura: es la lectura que hacemos de la propiedad 4 |
| 2026-12-22 | Mientras se lee la ventana, `Esc` cancela por un atajo del sistema, no por captura | Todavía no hay etiquetas en pantalla y la propiedad 4 prohíbe capturar |
| 2026-12-22 | Una etiqueta que ya se ve no cambia nunca; lo que llega tarde crece desde una rama reservada | Cambiarla justo antes de la tecla haría clic en otro elemento |
| 2026-12-22 | `Shift` clic derecho, `Ctrl` central, `Alt` doble, `Ctrl+Shift` solo mover; `Espacio` busca, `Tab` sigue haciendo clics | Se decide con la última letra, sin atajos aparte |
