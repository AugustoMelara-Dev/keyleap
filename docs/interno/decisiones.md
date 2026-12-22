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
| 2026-12-22 | Los elementos de una misma fila o columna eligen juntos de qué lado va la etiqueta | Cada uno por su cuenta saltaba de lado y una lista se leía en zigzag |
| 2026-12-22 | Sesión, captura y Windows se unen en `core/front.rs`, detrás del trait `Platform` | La unión también se prueba con secuencias al azar: ahí apareció una tecla que quedaba apretada |
| 2026-12-22 | Los modificadores se sueltan antes del clic y no se vuelven a apretar | Volver a apretarlos es la forma clásica de dejar uno pegado |
| 2026-12-22 | Atajos de fábrica: `Alt+.` etiquetas, `Alt+Shift+.` todas las ventanas, `Alt+,` cuadrícula, `Alt+-` desplazar | Una mano, sin chocar con Windows ni con los menús. Se cambian en ajustes |
| 2026-12-22 | Gana la propuesta «faro»: los dos jueces la eligieron sin verse | Se le sumó de `mora` y `teja` el bloque de color en la letra que falta, se angostó y se le sacó la sombra |
| 2026-12-22 | Las letras se dibujan con un rasterizador propio de 150 líneas en `core`, con los contornos guardados en el código | El mismo dibujo sirve en la app y en la página, sin cargar DirectWrite en reposo |
| 2026-12-22 | El acento es rosa y solo significa «tu próxima tecla actúa acá» | Azul es de Windows y VS Code, amarillo de carpetas, rojo error y verde éxito |
| 2026-12-22 | La ventana de ajustes usa controles de Windows de verdad, pintados con nuestro dibujo, y no GPUI, WebView2 ni Slint | GPUI Kit no compila con Rust 1.97. WebView2 abre conexiones propias y rompería «ninguna conexión de red». La licencia de Slint obliga a terceros. Un botón de Windows ya trae foco, teclado y Narrador |
| 2026-12-22 | El mismo atajo, con las etiquetas en pantalla, las cierra | Es lo que la mano intenta primero |
| 2026-12-22 | Dos clics nuestros seguidos en el mismo botón cuentan como doble clic, igual que con un mouse | Windows lo decide por tiempo y distancia. Falsearlo sería sorprender a la app |
| 2026-12-22 | Si la ventana se mueve con las etiquetas puestas, se cierran | Una etiqueta que ya no está sobre su botón confunde, aunque el clic se fuera a cancelar |
| 2026-12-22 | Los ajustes se guardan en un texto `clave = valor` en `%APPDATA%`, y el residente relee cuando la otra ventana avisa | Se puede leer y arreglar a mano, y no hace falta una librería |
