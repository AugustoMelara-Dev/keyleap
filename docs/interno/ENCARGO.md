# Encargo: Keyleap, hacer clic en todo Windows sin tocar el mouse

> Para **Claude Code en la nube** (claude.ai/code) con Opus 5.6. Sesión principal en esfuerzo **high** con ultracode activado; subagentes
> Opus 5.6 en **medium**.
> Es el único encargo: no hay otro prompt ni otro plan. Escrito el 22 de diciembre de 2026.
> «Keyleap» es un nombre provisional. Vive en una sola constante y en un solo script de renombrado.
> **Este repo es público desde el primer día, y este archivo también.** No pongas en ningún archivo nada privado.

## 1. Reglas fijas

| Regla | |
|---|---|
| Idioma | Conmigo, siempre en español. Lo que ve el mundo (código, commits, README, issues) va en **inglés**, porque el público es global. La app y la página salen en inglés y español. |
| Autoría | Commits a mi nombre, sin `Co-Authored-By`, sin «Generated with» y sin enlace de sesión. Copiá el autor del primer commit del repo: `git log --reverse --format='%an <%ae>'`, primera línea. |
| Ramas | Commit y push de **tu rama de trabajo** después de cada paso: en la nube, lo que no está en GitHub se puede perder. Nunca a `main` ni con force. |
| Publicar | No crees releases, no publiques en crates.io ni en winget y no escribas en ningún foro sin mi OK. Dejá todo listo para que yo apriete el botón. |
| GitHub Actions | **Permitido solo en este repo**, porque es público y los runners estándar son gratis. Solo `windows-latest`, `ubuntu-latest` y `windows-11-arm`. Nunca runners «larger»: esos se cobran siempre. Si el repo pasa a privado, Actions se apaga. |
| Gasto | USD 0. Ningún servicio de pago, ninguna clave. |
| Instalaciones | En la máquina virtual, lo que haga falta. Lo que yo tenga que instalar en mi laptop, preguntámelo. |
| Datos | Nada inventado: ni usuarios, ni testimonios, ni cifras de velocidad que no hayas medido, ni insignias falsas. |
| Autonomía | Si un paso no necesita mi opinión, seguí. Pará solo antes de algo destructivo o que toque algo fuera de este repo. Lo que dependa de mí va en «Bloqueado por Augusto» de `docs/interno/ESTADO.md` y seguís con lo demás. Lo que decidas solo va en `docs/interno/decisiones.md`. |
| Evidencia | Cada «pasa» lleva el comando y su salida, o el enlace a la corrida de Actions. Marcas: [EJECUTADO], [LEÍDO], [NO VERIFICADO]. |
| Final | Terminá con **Bloqueado por mí** (primero), **Cambió** y **Encontré**, con números reales, y esperá mi OK. |

Sé ambicioso en la calidad, no en la cantidad de funciones. Quiero una herramienta chica, terminada y perfecta. Si una forma mejor contradice
este encargo, usala y anotá qué problema resuelve y cómo se probó. No se negocian las reglas fijas, la regla central (sección 2), las diez
propiedades (sección 5) ni lo que queda fuera de la versión 1.

## 2. Qué construimos

Presionás un atajo. Sobre cada botón, enlace o campo visible aparece una etiqueta con una o dos letras. Escribís las letras y se hace el clic.
Las etiquetas desaparecen. Las manos nunca salieron del teclado.

**Para quién:** programadores y gente que escribe todo el día; personas con dolor de muñeca o dificultad para usar el mouse; quien trabaja en
laptop y odia el touchpad.

**Promesa:** todo lo que podés tocar con el mouse, lo podés tocar con dos letras.

> **Regla central: el clic cae siempre en el elemento que mostraba la etiqueta, o no cae.**
> Si la ventana se movió, el elemento desapareció o algo lo tapó, se cancela y se avisa. Un clic en el lugar equivocado puede borrar algo o
> mandar un mensaje. Es el peor error posible de esta app.

### Lo que ya existe (22 de diciembre de 2026)

Comprobalo en la ola 0 y buscá lo que falte.

| Proyecto | Qué es | Qué aprender |
|---|---|---|
| Homerow | Mac, de pago. Etiquetas y búsqueda por nombre | La referencia de acabado |
| hunt-and-peck | Windows, C#, abierto, unas 760 estrellas, sin mantenimiento según sus usuarios | Sus issues abiertos: ahí está lo que la gente pide |
| keyhop | Windows, Rust, abierto, 12 estrellas en noviembre, v0.4 | Competidor directo y activo. Mirá qué resuelve y dónde falla |
| Fluent Search | Windows, gratis, cerrado. Es un buscador que además etiqueta | Qué tan rápido es en la práctica |
| mousemaster | Windows, abierto, con cuadrícula y etiquetas | Modo cuadrícula |
| Neru | Mac y Linux parcial, abierto | Combinar árbol de accesibilidad con cuadrícula |

De estos proyectos se aprende el comportamiento. No se copia código, nombre, ícono ni textos. Hablá de ellos con respeto en el README.

**Por qué nos elegirían:** se ve terminada, abre al instante, funciona en las apps que la gente usa de verdad y explica cómo cuida el teclado.
Si en la ola 0 encontrás que alguien ya hace las cuatro cosas, decímelo antes de seguir.

### Versión 1: qué entra

1. **Etiquetas** en la ventana activa y, con otro atajo, en todas las visibles y la barra de tareas, en todos los monitores.
2. **Clic** izquierdo, derecho, doble, central y «solo mover el puntero». Modo continuo para hacer varios clics seguidos.
3. **Buscar por nombre:** escribís «guar» y quedan solo los elementos que coinciden. Sin tildes ni mayúsculas.
4. **Cuadrícula** para lo que ninguna app informa (juegos, lienzos, programas viejos): la pantalla se divide hasta llegar al punto. Es la red
   de seguridad de la promesa.
5. **Desplazamiento** con el teclado, eligiendo qué panel se mueve.
6. **Ajustes:** atajos, letras que se usan, tamaño y tema de las etiquetas, apps excluidas, iniciar con Windows, idioma.
7. **Primer uso** de 30 segundos: practicás haciendo tres clics de verdad y ya sabés usarla.
8. Ícono en la bandeja con pausar, ajustes y salir.

**Fuera de la versión 1:** OCR o visión, macros, modo Vim completo, plugins, cuentas, nube, telemetría, Mac y Linux. Van a `ROADMAP.md`.

### Confianza: esta app escucha el teclado

Un programa desconocido que lee el teclado parece un keylogger, y con razón. Entonces:
- En reposo solo hay atajos registrados con el sistema. La captura de teclas existe **únicamente** mientras las etiquetas están en pantalla.
- Ninguna conexión de red. «Buscar actualizaciones» se conecta solo cuando el usuario lo presiona, y dice a dónde.
- No se guarda ni se registra lo que se escribe, ni los nombres de los elementos de otras apps.
- `SECURITY.md` y una sección corta del README lo explican, con el archivo exacto donde se comprueba.

## 3. Dónde corre y cómo se comprueba

**Tu máquina virtual es Ubuntu y esta app es de Windows.** No se puede probar ahí. Se trabaja en tres niveles:

| Nivel | Dónde | Qué comprueba |
|---|---|---|
| 1. Núcleo | Tu máquina, segundos | Lógica pura: etiquetas, choques, máquina de estados, búsqueda, cuadrícula, propiedades. Además compila y pasa `clippy` para `x86_64-pc-windows-msvc` con `cargo-xwin` |
| 2. Windows real | GitHub Actions, `windows-latest` | La app corriendo en un escritorio de verdad: lee botones, dibuja etiquetas, recibe teclas, hace clic. Devuelve capturas, video, tiempos y registros |
| 3. Mi laptop | Mi Windows 11, al final | Lo que un runner no tiene: varios monitores, escalas mixtas, teclado en español, apps con sesión |

- **Lo primero de todo es demostrar el nivel 2** (ola 0). Hay reportes de que `windows-latest` tiene sesión interactiva y acepta capturas y
  `SendInput`, y Microsoft lo recomienda para pruebas de interfaz. Es [LEÍDO]: comprobalo antes de escribir la app.
- **Cómo te llegan las capturas.** Descargá los artefactos con `gh api`. Si el dominio de descarga está bloqueado, que el workflow los suba a
  una rama huérfana `evidence` y leelos con git. Esa rama se borra al final: el proxy no te deja borrar ramas, así que anotámelo.
- El proxy de GitHub no acepta GraphQL (`gh pr`, `gh issue`): usá `gh api repos/...`. Tampoco acepta subir tags: el release lo hace un workflow
  que yo lanzo.
- `workflow_dispatch` solo aparece cuando el archivo está en `main`. Mientras construís, los workflows se disparan con push a tu rama.
- No gastes corridas: agrupá cambios, cancelá la corrida anterior de la misma rama, guardá en caché la compilación y corré en Windows solo lo
  que el nivel 1 no puede ver. Mientras una corre, adelantá otra cosa.
- El runner es Windows Server y no tiene GPU dedicada. Sus tiempos sirven para comparar versiones; el número que se publica se mide también en
  mi laptop.
- **Los permisos de los workflows van al mínimo** (`contents: read` salvo donde haga falta) y las acciones de terceros, fijadas por hash.
- La máquina virtual es temporal: se pausa sin actividad y puede desaparecer. `docs/interno/ESTADO.md` tiene que alcanzar para retomar.

## 4. Arquitectura

Rust. Un proceso residente mínimo y una ventana de ajustes aparte que solo existe cuando se abre.

```
crates/core       lógica pura, sin Windows: etiquetas, disposición, estados, búsqueda, cuadrícula. También compila a WASM
crates/win        todo lo de Windows detrás de traits: leer elementos, dibujar, teclado, clic, monitores
crates/app        el residente: une core y win, bandeja, configuración
crates/settings   ventana de ajustes y primer uso
fixtures/         apps de prueba con botones conocidos: Win32, WinForms, WPF, WinUI y web
site/             página web, con el mismo núcleo en WASM
```

Las dependencias van en una sola dirección. `core` recibe el reloj y nunca conoce Windows. Ninguna `unsafe` fuera de `crates/win`, y cada una con
su comentario de por qué es correcta.

**Lo que ya se sabe de Windows.** Salió de la documentación de Microsoft; volvé a leerla antes de programar:
- Leer elementos uno por uno es lento, porque cada propiedad cruza de proceso. Se piden todos de una vez con `FindAllBuildCache` y un
  `CacheRequest` que traiga solo lo necesario.
- Las llamadas a UI Automation van en un hilo MTA propio que no sea dueño de ninguna ventana.
- Una app normal no puede controlar programas abiertos como administrador. Para eso hace falta `uiAccess`, que exige firma digital e
  instalación en Program Files. En la versión 1 se detecta y se avisa con claridad; dejá preparado el camino para cuando haya firma.

**Lo que tenés que averiguar con pruebas, no con suposiciones:**
- Chrome, Edge y las apps Electron suelen encender su árbol de accesibilidad solo cuando alguien lo pide. ¿Cómo se despierta, cuánto tarda la
  primera vez y qué le cuesta al navegador?
- Si la ventana de etiquetas toma el foco, se cierran los menús abiertos. ¿Cómo se capturan las teclas sin robarlo?
- ¿Clic por patrón de UI Automation o por entrada simulada? Decidí por tipo de elemento y con datos. La regla central manda.
- Dibujo: DirectComposition con Direct2D, ventana por capas u otra. Medí y elegí.

**Ventana de ajustes.** Probá primero GPUI Kit (Apache-2.0, componentes con estilo de shadcn/ui) y comparala con una alternativa. Decidí por cómo
se ve, accesibilidad, tamaño y memoria. Si la licencia de una librería obliga a cambiar la nuestra, descartala.

**Licencia del proyecto: MIT.** Una prueba (`cargo-deny`) revisa las licencias y las vulnerabilidades de las dependencias.

## 5. Lo que nunca puede pasar

Pruebas de propiedad con secuencias al azar, reloj simulado y fallas inyectadas:

1. Un clic en un elemento distinto del que mostraba la etiqueta.
2. Dos etiquetas iguales, o una que sea el comienzo de otra.
3. Una tecla que llegue a la app de abajo mientras las etiquetas están en pantalla.
4. Una tecla capturada cuando no hay etiquetas en pantalla.
5. Captura de teclado que sobreviva a un error, un cierre o una espera agotada.
6. `Esc` que no cancele al instante, en cualquier estado.
7. Una tecla modificadora que quede «pegada» después de usar la app.
8. Una app colgada que congele la nuestra: toda lectura tiene un límite de tiempo y muestra lo que alcanzó a leer.
9. Una etiqueta fuera de la pantalla o tapando por completo a otra.
10. Texto del usuario, contraseñas o nombres de elementos escritos en disco o en un registro.

## 6. Diseño: que se vea nítido

En el primer mensaje te adjunto cinco capturas de otro producto mío. **Son el nivel de acabado que quiero, no el estilo de esta app.** Son
privadas: no las subas al repo. Lo que tienen y vas a igualar:
- una frase grande en dos tonos que dice lo importante antes que cualquier otra cosa;
- superficie casi blanca, líneas de 1 px y jerarquía por tamaño y peso, no por cajas;
- **una sola idea visual propia** que se repite en todo: marca, estados e ilustración principal;
- el producto funcionando dentro de la portada, no una imagen de él;
- una acción principal por pantalla y textos que suenan a una persona.

**La idea propia de esta app: la etiqueta.** Esa tecla chiquita con una letra es el ícono, el logo, el lenguaje de la página y el producto mismo.
Encontrá la mejor forma de dibujarla. Tiene que reconocerse a 16 px en la bandeja.

### Las superficies

| Superficie | Qué tiene que lograr |
|---|---|
| **Etiquetas** | Es el 95 % de la app. Se leen al instante sobre fondo blanco, negro, foto o video. No tapan el texto del botón. La letra ya escrita se apaga y la que falta resalta; las que no coinciden desaparecen. Con 300 en pantalla se entiende igual |
| **Buscar por nombre** | Una sola línea, centrada abajo, con el número de coincidencias. Nada más |
| **Cuadrícula** | Precisa y liviana: líneas finas y letras claras |
| **Primer uso** | Tres clics de práctica con botones de verdad. Sin carrusel de bienvenida |
| **Ajustes** | Una ventana, cuatro secciones como máximo. Cada cambio se ve en una vista previa en vivo con etiquetas reales |
| **Bandeja** | Encendida, en pausa y con problema se distinguen sin leer |
| **Instalador** | Con nuestra marca, sin pedir administrador, y desinstala sin dejar restos |
| **Página web** | GitHub Pages. **Se navega con el propio producto:** presionás una tecla y aparecen etiquetas sobre los enlaces de la página, con el mismo núcleo en WASM. El visitante entiende todo en cinco segundos sin leer |
| **README** | El GIF arriba, una frase, un comando para instalar. Lo demás, abajo |

**Con qué se construye.** Tokens en un solo lugar, compartidos por la app y la página. Monocromo con un acento. Tipografía de licencia libre incluida
en el repo. Claro, oscuro y **alto contraste de Windows**. Movimiento de 120 ms o menos, solo si explica algo, y ninguno si el sistema pide
reducirlo. Las etiquetas aparecen sin animación: la velocidad es parte del diseño.

**Evitá, con nombre:** degradados morados; vidrio esmerilado; fondo crema; tarjeta dentro de tarjeta; tres columnas iguales de ícono, título y frase;
etiqueta en píldora sobre el título; emojis como íconos; brillos de neón estilo gamer; robots; capturas falsas; «potencia», «revoluciona», «blazingly
fast», «supercharge». Después del primer intento, sumá a esta lista lo genérico que haya salido.

**Medible, en una prueba:** contraste AA, texto de 14 px o más en ajustes y página, sin desbordes a 100, 125, 150 y 200 % de escala, foco visible, todo
alcanzable con teclado y leído bien por Narrador. Una app de accesibilidad que no es accesible es una vergüenza.

### Cómo se pule cada superficie

1. Versión completa y funcionando.
2. Capturas reales desde Windows (página web: a 375, 1366 y 1920 px), en claro y oscuro. Miralas en grande y arreglá lo peor primero.
3. Tratala como borrador: un juez nuevo, que solo ve capturas, aplica la rúbrica del anexo B y dice qué se ve hecho por una máquina.
4. Otra pasada completa. Entre la versión anterior y la nueva se queda la que gane a ciegas.
5. Máximo cuatro rondas. Lo que quede se anota con su captura.

## 7. Metas

Si una no se alcanza, se reporta el número real y qué la frena. Nunca se finge.

1. Del atajo a las etiquetas visibles: **menos de 100 ms** en el 95 % de los casos con la app ya abierta, en Explorador, Edge y VS Code.
2. En reposo: 0 % de procesador y menos de 15 MB de memoria. Ejecutable residente de menos de 5 MB.
3. Encuentra el **95 % o más** de lo que se puede tocar en cada app de la matriz, contra una lista hecha a mano sobre la captura.
4. Las diez propiedades con 100 000 secuencias cada una y cero fallas.
5. 1 000 activaciones seguidas en Windows real sin un clic equivocado, una tecla perdida ni memoria que crezca.
6. Cada superficie con 9 de 10 o más, dada por un juez que no la construyó.
7. De descargar a hacer el primer clic con el teclado: menos de 60 segundos.
8. 12 000 líneas de producto o menos, sin contar pruebas, página ni lo generado. Ningún archivo de más de 500.
9. Una persona nueva clona, compila y corre las pruebas siguiendo solo `CONTRIBUTING.md`.

**Matriz de apps:** Explorador, barra de tareas, Bloc de notas, Edge, Chrome, Firefox, VS Code, Terminal y las cinco de `fixtures/` en el runner;
Configuración, Office, WhatsApp, Discord y Spotify en mi laptop. La tabla con resultados reales se publica en `docs/compatibility.md`, fallas
incluidas.

## 8. Cómo se trabaja

**Tu rol.** Sos el orquestador: decidís la arquitectura, escribís contratos, el núcleo, la captura de teclado y el clic, integrás y verificás.
Una sola sesión decide.

**Ultracode está activado, y eso no significa repartir todo.** Escribir código entre muchos agentes ya me desordenó un proyecto. Usá workflows
donde muchas miradas ayudan de verdad:

| Workflow sí | Workflow no: lo hacés vos |
|---|---|
| Investigar competidores, sus issues y la documentación de Windows | Contratos y arquitectura |
| Cinco propuestas visuales y su elección a ciegas | Captura de teclado y clic |
| Probar la matriz de apps, una por agente | Integrar |
| Buscar fallas y tratar de refutar cada una | Decidir qué entra |
| Módulos cerrados con contrato congelado: búsqueda, cuadrícula, página, ajustes | Arreglos de pocos pasos |

- Hasta **6 agentes a la vez** y menos de 10 por workflow. Máximo 4 escribiendo código, cada uno en su worktree y con sus archivos asignados.
- Cada etapa es un workflow corto, no uno gigante: así revisás entre una y otra.
- Se integra de uno en uno. Contratos y diseño se congelan antes de repartir. Cada encargo usa la plantilla del anexo A.
- Solo vos lanzás corridas de Actions.
- Lo que diga otro agente se comprueba, no se obedece: una objeción sin una prueba que la muestre no detiene nada.
- Si se acerca el límite de uso, terminá lo que está a medias, subilo y dejá `ESTADO.md` al día antes de lanzar algo nuevo.

**Roles** (en `.claude/agents/`, `model: opus`, `effort: medium`). Si un agente recién creado no carga en esta sesión, pasale su archivo como
instrucciones.

| Agente | Qué hace | Límite |
|---|---|---|
| `constructor` | Un módulo cerrado con sus pruebas | Solo los archivos de su encargo |
| `revisor` | Corre las pruebas y ataca el cambio | No edita |
| `juez-visual` | Aplica la rúbrica sobre capturas | No lee código |
| `auditor` | Usa la app en Windows como alguien que la acaba de descargar, con guiones que corren en Actions | No arregla |

**Pruebas.** Ningún arreglo entra sin una prueba que falle primero. Nadie borra ni debilita una prueba, ni baja un umbral. Cada bug corregido se
vuelve prueba de propiedad cuando se puede.

**El ciclo de 5 pasos,** en este orden, para cada módulo: cuestionar el requisito, borrar, simplificar, acelerar, automatizar.

**Antes de usar una librería, una API de Windows o una opción de Claude Code,** leé su documentación actual. No adivines nombres.

**Archivos que sobreviven a la compactación,** en `docs/interno/`: este encargo, `ESTADO.md` (ola, siguiente paso exacto, bloqueos, menos de 100
líneas), `tareas.json` (id, ola, archivos, comando, estado) y `decisiones.md`. En la raíz, `CLAUDE.md` con menos de 80 líneas. Un commit por paso.

## 9. Olas

Cada ola cierra con su prueba de salida. No pidas permiso entre olas, salvo donde lo dice. Antes de empezar cada una, decime en una frase qué
vas a hacer.

**Ola 0 · Demostrar que se puede trabajar así.** Solo vos, más un workflow de investigación.
- Kit del anexo C, estructura del repo y nivel 1 funcionando.
- Un programa mínimo que corra en `windows-latest`: abre el Bloc de notas, lista sus botones con UI Automation, dibuja una etiqueta encima, recibe
  una tecla simulada, hace clic y devuelve captura y video.
- Investigación: qué se quejan los usuarios de cada competidor y qué función piden más. Con enlaces.
- Diez nombres posibles: palabras en inglés cortas, fáciles de decir en español, sin nada raro ni inventado a la fuerza. Comprobá que no choquen en
  GitHub, crates.io y winget. Me los dejás en «Bloqueado por Augusto» y seguís con Keyleap.

*Salida:* la captura de Windows real, vista por vos. **Si el escritorio del runner no sirve, pará y explicámelo:** la alternativa es conectar mi
laptop a la sesión, y eso lo decido yo.

**Ola 1 · Demostrar que es rápido.** Solo vos.
- Lectura con caché, medida en Explorador, Edge y VS Code: en frío, en caliente y con cientos de elementos. Las cuatro preguntas abiertas de la
  sección 4, contestadas con números.

*Salida:* tabla de tiempos. Si después de optimizar ninguna de las tres baja de 200 ms en caliente, pará y decime qué opciones quedan.

**Ola 2 · Núcleo y dirección visual.** En paralelo.
- *Vos:* contratos, `core` completo, captura de teclado, clic seguro y las diez propiedades.
- *Workflow:* cinco propuestas de la etiqueta y su sistema, cada una con las mismas cuatro piezas: 60 etiquetas sobre una captura real clara y otra
  oscura, ajustes, ícono a 16 y 256 px, y primer pantallazo de la página. Un juez elige a ciegas. Te quedás con la ganadora y le sumás lo mejor de
  las otras.

*Salida:* propiedades en verde y `docs/design.md`. **Aquí se congelan contratos y diseño.** Mandame la ganadora y las otras cuatro en el chat, y seguí
sin esperarme.

**Ola 3 · La app completa.** Hasta cuatro constructores: (1) búsqueda y cuadrícula, (2) desplazamiento, monitores y escalas, (3) ajustes, primer uso y
bandeja, (4) página web e instalador.

*Salida:* todo lo de «qué entra» funcionando en Windows real, con video de cada función.

**Ola 4 · Pulir y romper.** Pulido por superficie. Workflow que busca fallas y otro que intenta refutarlas. Matriz de apps completa.

*Salida:* metas 1 a 6, cero P0 y cero P1. P0: clic equivocado, tecla perdida, cuelgue o dato expuesto. P1: falla visible.

**Ola 5 · Repo que da ganas de usar.**
- README en inglés y `README.es.md`: GIF, frase, instalación, atajos, privacidad, compatibilidad y comparación honesta.
- `CONTRIBUTING.md`, `SECURITY.md`, `CHANGELOG.md`, `ROADMAP.md`, plantillas de issues y diez tareas buenas para primera contribución, bien explicadas,
  como borradores.
- Workflow de release que yo lanzo a mano: compila x64 y ARM64, instalador y versión portable, SHA-256 y procedencia. Manifiesto de winget listo.
- La app sale **sin firma** al principio: Windows va a mostrar un aviso y el README lo dice sin vueltas. Dejá preparada la solicitud a SignPath
  Foundation, que firma gratis proyectos abiertos. Puede pedir que el proyecto ya tenga algo de uso.
- `docs/interno/lanzamiento.md`: GIF de 10 segundos y video de 30 grabados en Windows real, y borradores para Show HN, Reddit, Product Hunt y X, en
  inglés y español. Tono humilde: un estudiante de Honduras que hizo la herramienta que quería usar. Son borradores para que yo los reescriba con mis
  palabras. Nada de pedir ni comprar estrellas.

*Salida:* un `auditor` nuevo, sin contexto, instala desde el artefacto y sigue el README sin trabarse.

**Ola 6 · Verificación cruzada.** Un `revisor` que no vio el trabajo intenta romper la regla central y las diez propiedades, y comprueba 15 afirmaciones del
README y del informe elegidas al azar. Se arregla y se repite con revisor nuevo.

*Salida:* todo en verde sobre el último commit.

## 10. Terminado significa

- `tareas.json` sin pendientes, salvo las que esperan por mí, con lo que las destraba.
- Nivel 1 y nivel 2 en verde sobre el último commit, con el enlace.
- Cada superficie con 9 o más. Cada función con su video.
- Una persona que nunca oyó hablar de esto instala, entiende y hace su primer clic en menos de un minuto.
- Sin código muerto, `git status` limpio y la rama subida.

## 11. Al terminar

Un resumen en el chat: **Bloqueado por mí**, **Cambió**, **Encontré**, con las nueve metas y su número. Mandame ahí el GIF, las capturas de cada superficie y el
enlace para descargar el instalador de prueba.

Dejá `docs/interno/PROBAR-EN-MI-LAPTOP.md`: 15 minutos de pruebas en orden, cada una con lo que tengo que ver. Y `docs/interno/LANZAR.md`: los pasos exactos
que hago yo, desde unir la rama hasta el día del lanzamiento, incluido borrar `docs/interno/`. Esperá mi OK.

---

## Anexo A. Encargo a un constructor

```
Objetivo: <qué logra el usuario cuando esto existe>
Terminado: <condiciones que se comprueban con un comando o una captura>
Tocás: <archivos>   No tocás: todo lo demás, y nunca contratos ni tokens
Contratos que usás: <rutas>   Ejemplo a imitar: <archivo>
Versión completa: vacío, error, teclado, claro, oscuro, alto contraste y escalas
Prueba: <comando del nivel 1>. Si necesitás Windows real, decime qué hay que correr
Si falta algo en un contrato, no lo inventés: devolvé qué falta y seguí con el resto
Entregá: commit en tu rama, salida de la prueba y qué quedó flojo. Menos de 200 palabras
```

## Anexo B. Rúbrica del juez visual

Un punto por cada «sí». El juez ve capturas, no código, y no sabe cuál versión es la nueva.

1. En dos segundos se sabe qué es y qué hacer.
2. Las etiquetas se leen sobre cualquier fondo sin tapar lo que nombran.
3. Bordes, líneas de base y espacios siguen una sola cuadrícula.
4. La jerarquía sale del tipo y del peso, no de cajas.
5. El color significa algo y siempre lo mismo.
6. Los estados se entienden sin leer.
7. Los textos son cortos, concretos y suenan a una persona.
8. Al lado de Homerow, Raycast o Linear no se ve de menor categoría.
9. Oscuro, alto contraste y 200 % de escala se ven diseñados, no adaptados.
10. La etiqueta se reconoce como idea propia, y no hay nada de la lista de «Evitá».

## Anexo C. Kit de configuración

`.claude/settings.json`. Comprobá cada clave en la documentación antes de guardarla:

```json
{
  "attribution": { "commit": "", "pr": "", "sessionUrl": false },
  "worktree": { "baseRef": "head" },
  "workflowSizeGuideline": "medium",
  "permissions": {
    "deny": [
      "Bash(git push --force*)",
      "Bash(git push -f*)",
      "Bash(git push origin main*)",
      "Bash(git push origin HEAD:main*)",
      "Bash(cargo publish*)",
      "Bash(gh release create*)",
      "Bash(npm publish*)"
    ]
  }
}
```

- `.claude/hooks/retomar.mjs`, en `SessionStart`: al empezar, retomar o compactar, recuerda este encargo y muestra `docs/interno/ESTADO.md`. Usa rutas que sirvan
  en Linux y en Windows.
- `.claude/agents/`: los cuatro roles de la sección 8.
- `scripts/verify`: todo el nivel 1 en un comando. Imprime cada puerta y su tiempo.
- Tu primer commit se comprueba con `git log -1 --format='%an <%ae>%n%B'`: mi nombre, sin coautores ni enlaces.
