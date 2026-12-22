# Decisiones

| Fecha | Decisión | Por qué |
|---|---|---|
| 2026-12-22 | `scripts/verify` corre las puertas en paralelo, cada una con su `CARGO_TARGET_DIR` | El candado de compilación de cargo las hacía esperar en fila |
| 2026-12-22 | `windows` 0.101 (oficial de Microsoft) y no el crate `uiautomation` | Una dependencia menos y control total de qué se pide en cada `CacheRequest` |
| 2026-12-22 | El programa de prueba comprueba cada clic preguntándole a Windows (ventana maximizada, menú abierto), no confiando en `SendInput` | Es la regla central aplicada a las pruebas |
| 2026-12-22 | Las cinco capturas privadas no se copian ni se describen en el repo | Pedido de Augusto |
