# Investigación de la ola 0

22 de diciembre de 2026. Seis agentes investigaron y otros dos intentaron refutar: 196 afirmaciones confirmadas, 1 incorrecta (corregida aquí) y 13 sin comprobar. Todo es [LEÍDO], salvo donde se indica. Las citas de issues pasaron por una herramienta que resume.

## ¿Alguien ya hace las cuatro cosas?

No encontramos ninguno que lo demuestre: verse terminada, abrir al instante, servir en las apps de verdad y explicar cómo cuida el teclado. **Pero la ventaja es más chica de lo que decía el encargo.** No vamos a escribir «el primero» ni «el único».

| Proyecto | Estado | Lo que le falta frente a las cuatro |
|---|---|---|
| [Neverclick](https://www.neverclick.com/) | Gratis, cerrado, v0.5.0 del 14 de diciembre de 2026. Usa visión, no accesibilidad | No explica cómo funciona su captura de teclas; dice usar unos 200 MB. Su verificación de actualizaciones manda un identificador |
| [Mouseless](https://mouseless.click/faq) | De pago, cerrado. La mejor explicación del teclado que vimos | Las etiquetas por elemento están en beta; la primera vez en Chromium puede etiquetar solo el encabezado |
| [Fluent Search](https://fluentsearch.net/) | Gratis, cerrado, 1.5 estable | Su política no menciona el teclado; [cierra menús al activarse](https://github.com/adirh3/Fluent-Search/issues/1319) |
| [Neru](https://github.com/y3owk1n/neru) | MIT. **El encargo quedó viejo: ya funciona en Windows, en beta** | Se instala por script y se configura en TOML |
| [KeySteer](https://dccif.github.io/KeySteer/en/performance) | GPL, Rust, Windows y macOS. El rival técnico más directo | [Builds que no arrancan en algunos procesadores](https://github.com/dccif/KeySteer/issues); no explica qué hace con las teclas |
| [mousemaster](https://github.com/petoncle/mousemaster) | Gratis, muy activo, 934 estrellas | Se configura renombrando un archivo `.properties` |
| [hunt-and-peck](https://github.com/zsims/hunt-and-peck) | 825 estrellas, último cambio en febrero de 2023, **sin licencia** | Lento, sin clic derecho ni doble, atajo fijo |
| [keyhop](https://github.com/rsaz/keyhop) | v0.5.0, sin cambios desde mayo de 2026 | Su ventana toma el foco |

PowerToys no tiene nada parecido: el [pedido](https://github.com/microsoft/PowerToys/issues/17144) sigue abierto desde 2022.

## Qué se quejan y qué piden

1. **Velocidad**, lo primero en todos. [Issue 1](https://github.com/zsims/hunt-and-peck/issues/1) y [36](https://github.com/zsims/hunt-and-peck/issues/36) de hunt-and-peck.
2. **Etiquetas chicas en 4K** ([36](https://github.com/zsims/hunt-and-peck/issues/36)).
3. **Clic derecho, doble clic y solo enfocar.** Lo más pedido.
4. **Pestañas de Chrome que se etiquetan y no responden** ([14](https://github.com/zsims/hunt-and-peck/issues/14)): la app dice que se puede «seleccionar» y no pasa nada.
5. **Discord y otras apps Electron** sin etiquetas ([54](https://github.com/zsims/hunt-and-peck/issues/54)).
6. **Atajos fijos** que chocan con otros o con teclados que no son de Estados Unidos.
7. **Etiquetas viejas que siguen vivas** después de cambiar de ventana ([mousemaster 90](https://github.com/petoncle/mousemaster/issues/90), tiene un arreglo por configuración): justo lo que prohíbe nuestra regla central.

## Lo que cambia la arquitectura

- Chrome trae UI Automation encendido desde la versión 138, y Electron desde la 39. El árbol de la página se arma cuando alguien lee el nombre o el tipo; leer solo el rectángulo no lo despierta. Se arma aparte, así que la primera lectura puede venir incompleta.
- Una vez despierto, Chromium no lo apaga hasta cerrar el navegador.
- `uiAccess` sirve para apps de administrador y para dibujar sobre el menú Inicio. Exige firma y Program Files, y Microsoft lo reserva a [tecnología de asistencia](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-securityoverview).
- Windows no avisa cuando quita una captura de teclado por lenta: se instala de nuevo en cada activación.
- SignPath Foundation pide una versión ya publicada y reputación comprobable: no sirve para el primer día.

## Ventana de ajustes

| Opción | Licencia | Medido o leído |
|---|---|---|
| GPUI Kit 1.1.0 | Apache-2.0 | No compila con Rust 1.97 ni cruzado desde Linux. 1.0 salió el 14 de diciembre |
| Slint 1.19.1 | GPLv3 o gratuita con atribución | 9.7 MB, sin GPU, AccessKit. Obliga a mostrar su marca |
| windows-reactor 0.101 (WinUI 3) | MIT/Apache | 1.4 MB más un entorno de unos 50 MB. Preliminar |
| WebView2 con `wry` | MIT/Apache | 0.5 MB. Alto contraste por CSS y los mismos tokens que la página. Gasta memoria mientras está abierta |
| egui | MIT/Apache | 8.6 MB |

Se decide en la ola 3 con prototipos medidos.
