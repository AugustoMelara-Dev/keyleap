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
| 2026-12-23 | Leer y hacer clic van en dos hilos distintos | Con todas las ventanas a la vista, una colgada frenaba el clic en las demás |
| 2026-12-23 | Antes del clic también se compara el nombre, el tipo y la fila. Los nombres quedan solo en memoria y se borran al terminar | Una lista reusa el mismo botón para otra cosa: mismo lugar, otro archivo |
| 2026-12-23 | En WPF el clic izquierdo usa el patrón del botón, no la entrada simulada | Allí una capa decorativa recibe el mouse y ninguna consulta la ve. El patrón activa siempre el elemento que mostraba la etiqueta. Límite: si esa capa lo tapaba, lo activa igual |
| 2026-12-23 | Un menú que abre nuestro clic recibe etiquetas solo, sin pedirlas | Apretar `Alt` cierra los menús antes de que llegue el resto del atajo. Límite: un menú abierto con el mouse se cierra al apretar `Alt+.` |
| 2026-12-23 | Si la ventana en uso es de un administrador se avisa al pedir etiquetas, no al hacer clic | Windows le entrega las teclas a ella y no a nosotros |
| 2026-12-23 | Ninguna etiqueta queda tapada más de un 40 % por las demás | Con 300 en pantalla, dos o tres juntas podían esconder a una sin que ninguna la tapara entera |
| 2026-12-23 | En el Explorador cada fila lleva una sola etiqueta | Fecha, tipo y tamaño se informan como campos, y un clic en ellos es un clic en la fila |
| 2026-12-23 | Al desinstalar quedan notas que Windows escribe solo: MuiCache, UserAssist, UFH\SHC y otras. La prueba las muestra y no las cuenta | Las guarda para cualquier programa y borrarlas sería meterse en lo que no es nuestro |
| 2026-12-24 | Si la ventana se mueve con las etiquetas puestas, se avisa «se movió» además de cerrarlas | Las teclas iban para las etiquetas: hay que decir por qué ya no están |
| 2026-12-24 | Lo que llega tarde recibe siempre dos letras, de un grupo reservado | Una etiqueta de tres letras cuesta más que esperar, y las que ya se ven no cambian |
| 2026-12-24 | En WPF los interruptores se activan con foco y espacio | Su patrón cambia el valor sin avisarle a la app, como si nadie hubiera hecho clic |
| 2026-12-24 | Primero se leen las ventanas que contestan un mensaje vacío en 40 ms | Una ventana colgada demoraba las etiquetas de las que sí andan. La prueba nueva cuelga la que está en uso |
| 2026-12-24 | Un panel que ya muestra el 97 % de lo suyo no se ofrece para desplazar | VS Code dice que toda su ventana se desplaza, por el borde |
| 2026-12-24 | Un menú se espera hasta 2 s después del clic | En un runner lento tardó 1 s, y la espera era de 0.9 s. Si pedís etiquetas antes, la espera termina |
| 2026-12-24 | Los programas se muestran con el nombre que traen, y con el del archivo si se repite o no se puede escribir | Nadie conoce `code.exe` por ese nombre |
| 2026-12-24 | Si cambia la ventana en uso mientras se lee, se lee de nuevo la que quedó adelante | Las etiquetas aparecían sobre la ventana anterior |
| 2026-12-24 | Botones iguales llevan la etiqueta en el mismo lugar, y la etiqueta toca a su elemento | Con 2 px de separación, en una lista apretada no se sabía de cuál era. La prueba de la página lo exige |
| 2026-12-24 | No se etiqueta lo que el navegador informa sobre la página y no está ahí | Salían etiquetas sobre botones que no se ven |
| 2026-12-25 | La cuadrícula amplía en su lugar la parte elegida, con una copia de la pantalla | En el tercer paso las letras tapaban el punto. La copia vive solo en memoria mientras la cuadrícula está abierta |
| 2026-12-25 | Una ventana con barra de título que se abre después de un clic no es un menú | Aparecían etiquetas sin pedirlas sobre cualquier programa recién abierto. Lo mostró la película `settings` |
| 2026-12-25 | De los menús de Firefox se toman solo las entradas del menú | Firefox contesta por su menú con la ventana entera, y las letras caían en los enlaces de atrás |
| 2026-12-25 | El desinstalador pregunta con «Quitar» y «Conservar», y después se llama a sí mismo en modo silencioso | Inno Setup solo sabe preguntar con Sí y No |
| 2026-12-25 | En el teléfono la página ofrece mandar el enlace a la PC, no descargar | Un instalador de Windows no sirve ahí |
| 2026-12-25 | Un menú recién abierto lleva letras solo si nadie tocó nada después del clic | Un menú abierto a mano hasta 2 s después perdía el teclado. Se compara la hora del último evento, que no dice cuál tecla fue |
| 2026-12-25 | En WPF todo lo lento pasa antes del último momento para cancelar, y si pulsar falla no se prueba con el mouse | Podían salir dos clics, o uno después de cancelar |
| 2026-12-25 | Un elemento con el mismo nombre y lugar que otro solo vale por el otro en el marco de la ventana | Un botón nuevo podía pasar por el que tenía la etiqueta |
| 2026-12-25 | Un archivo de ajustes ilegible no es un primer uso, y se guarda una copia antes de escribir encima | Se perdía lo que la persona había elegido |
| 2026-12-25 | La página usa las letras de la app menos la W | Ctrl con una letra es clic central, y Ctrl+W cierra la pestaña antes de que la página se entere |
| 2026-12-25 | Un enlace web de dos líneas se toca al comienzo de la última | El centro de su rectángulo podía caer en el hueco que deja la primera línea. Edge y Chrome pasaban de 24 a 25 |
| 2026-12-25 | Primero se instala la captura y después se mira qué teclas están apretadas | Una tecla que cambiaba en el medio quedaba pegada o elegía una etiqueta |
| 2026-12-25 | Si Windows no deja preguntar por un programa, se trata como de administrador | Las teclas le llegarían a él y no a nosotros. [LEÍDO]: en Actions no hay una segunda cuenta para probarlo |
| 2026-12-25 | La casilla de WPF en una ventana de atrás se toca con el mouse, sin mover antes el foco. Si el foco se movió, se comprueba el lugar de nuevo | Al enfocar, una lista puede correrse. En Windows real no se reprodujo: la prueba ya pasaba. Queda como refuerzo de la regla central |
| 2026-12-25 | Cuando no hay lugar para todas las etiquetas, todas van al mismo punto de su elemento | Con 984 celdas a 200 % quedaban 12 escondidas |
| 2026-12-25 | Los ajustes guardan una copia si el archivo cambió por fuera, y siempre devuelven los atajos | Un disco lleno dejaba la app sin atajos |
| 2026-12-25 | Límite conocido: una hoja de cientos de celdas muy chicas que el navegador entrega en dos partes puede mostrar etiquetas sobre la celda vecina | Escribirlas toca la celda correcta. Corregirlo empeoraba otros casos |
| 2026-12-25 | Antes de un clic en una página se pregunta tres veces, con 25 ms entre una y otra, qué hay en el punto | Chromium contesta al instante con lo que sabía y recién después busca. En Edge un clic llegó a lo que tapaba el botón (corrida 51714220701). Cuesta unos 50 ms por clic |
| 2026-12-25 | Un menú recibe letras cuando sus entradas llevan 75 ms quietas, y 300 ms si todavía esconde alguna | En la película, el menú «New» del Explorador se leyó a medio abrir y tres entradas quedaron sin letra |
| 2026-12-25 | De dos elementos en el mismo lugar, la etiqueta es del que está encima, y solo vale lo que rodea al nuestro, nunca lo que tiene al lado | Dos láminas que se turnan: la etiqueta de una hacía clic en la otra. Lo encontró el revisor de la ola 6 |
| 2026-12-25 | Un botón que llena un elemento y no estaba cuando salió la etiqueta no es ese elemento | Una fila que estrenaba «Borrar» dejaba que el clic cayera ahí |
| 2026-12-25 | Si hay otro con el mismo nombre, se compara lo escrito a los lados antes del clic. En listas, el contenido de la fila | El «Borrar» de una tarjeta borraba a otra persona en Chrome, Edge y Firefox (corrida 51720016421). Ahora se niega (51720866008) |
| 2026-12-25 | Con Ctrl o Shift apretado entre dos clics seguidos, la captura espera 1.5 s como mucho y después se cancela todo | Duraba hasta 3.7 s, más de lo que promete SECURITY.md, y `Esc` no cancelaba. Antes esos clics lentos seguían; ahora hay que pedirlos de nuevo |
| 2026-12-25 | Una etiqueta tapa a otra un 20 % como mucho; antes, 40 % | Se perdía una letra al final de la barra de tareas |
| 2026-12-25 | El desinstalador pregunta en una ventana nuestra, con el foco en «Conservar» | El cuadro de Inno Setup no deja elegir el botón de partida |
| 2026-12-25 | Lo escrito alrededor de un botón se compara subiendo de nivel hasta que ningún otro igual tenga lo mismo, y también adentro de los párrafos | «Editar» y «Quitar» juntos en cada tarjeta: el vecino más cercano era siempre el mismo y el clic quitaba a otra persona (corrida 51724990543) |
| 2026-12-25 | Un enlace que nadie más repite vale por su nombre, aunque cambie el resto de su renglón | Con un reloj al lado se negaba siempre |
| 2026-12-25 | Un botón con letra propia adentro de una lista desplegable no es la lista | El clic en la lista quitaba una de las opciones elegidas |
| 2026-12-25 | Se vuelve a mirar el elemento justo antes del clic con el mouse | Buscar el punto tarda 50 ms o más en una página, y ahí podía cambiar |
| 2026-12-25 | Un solo panel se elige solo aunque la lectura llegue en dos partes | Lo encontró el auditor en el Bloc de notas: `J` no bajaba |
| 2026-12-25 | La prueba del auditor queda en `packaging/newcomer.ps1` y corre con el instalador | Hace lo que haría alguien que solo leyó el README |
| 2026-12-25 | El desinstalador borra también el aviso de inicio que anota Windows (`RunNotification`) | Apareció en ARM64 y la app promete no dejar nada |
| 2026-12-25 | Los jueces visuales pararon en la cuarta ronda, sin llegar a 9 en todas las superficies | Es el límite puesto. Notas en ESTADO.md. Después de esa ronda solo se arregló la letra tapada de la barra de tareas |
| 2026-12-25 | El nombre es TagLeap | Augusto pidió que lo eligiera yo. Dice lo que hace, y era el más libre de los diez |
| 2026-12-25 | Las etiquetas de una barra apretada van en una sola línea, corridas solo hacia los lados | En 14 ventanas reales se tapaban entre sí: Firefox 40 veces, ahora 0; VS Code 97, ahora 12; Explorador 98, ahora 88 |
| 2026-12-25 | En la cuadrícula, las letras respetan el tamaño elegido aunque tapen algo | Un juez pidió achicarlas a 175 %. Quien agranda la pantalla necesita letras grandes |
| 2026-12-25 | La barra del instalador se dibuja a mano, y el desinstalador no tiene barra | La de Windows es verde, un color que acá no dice nada, y quitar tarda un instante |
| 2026-12-25 | En la página, el mapa muestra cuadros sin letras hasta que se abre la cuadrícula | Letras que todavía no responden engañarían |
| 2026-12-25 | Una quinta ronda de jueces, solo donde algo cambió | El encargo ponía cuatro. Augusto pidió después que todo quedara profesional |
| 2026-12-25 | En el primer uso, el ícono de la ventana no lleva etiqueta | No es un botón para practicar, y abre un menú que confunde |
| 2026-12-25 | La última ventana del desinstalador se pone al frente a mano, sin una prueba que haya fallado antes | Quedó detrás de otra una sola vez (package 51733091519, en una captura). Con otra ventana abierta a propósito, la prueba pasó también sin el arreglo: no se pudo repetir. La prueba queda |
| 2026-12-25 | En la página se puede intentar engañar a la app: un aviso cae sobre «Borrar» justo después de su letra | La regla central se entiende mejor si uno la prueba |
| 2026-12-25 | Un botón que comparte el nombre con otro se reconoce por lo que tiene escrito alrededor, también dentro de tablas y listas. Se mira hasta seis niveles hacia afuera | En tablas web que reutilizan sus filas, el clic llegó al botón de otra persona: «Archive» y «Cancel» en Firefox, «Share» en Firefox, «Undo» en Chrome y Edge (matrix 51749126015 y 51751869284). Un primer arreglo, comparar toda la línea, abrió otro hueco («Book»); lo encontró un revisor. Con el definitivo se niegan todos (51752711432) |
| 2026-12-25 | Se siguen leyendo todos los textos de una ventana, no solo los controles | Leer menos bajó una página de 300 enlaces de 83 a 52 ms, pero se pierde el texto que distingue dos cosas con el mismo nombre: el clic llegó a otra (matrix 51748089689) |
| 2026-12-25 | Ajustes usa un solo tipo de renglón y de interruptor | Atajos tenía interruptores, y Programas y Windows, casillas |
| 2026-12-25 | El menú de la bandeja sigue siendo el de Windows, sin tema oscuro propio | Oscurecerlo pide funciones que Microsoft no documenta |
| 2026-12-25 | Las corridas de un pull request de este mismo repo no repiten las del push | Era el mismo trabajo dos veces |
