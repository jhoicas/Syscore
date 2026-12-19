# DESIGN.md: Syscore (version inicial)

Reemplazable o afinable con un `DESIGN.md` de Google Stitch.

## Direccion de arte
**Corporativo tecnico, industrial de precision.** Alto contraste, cero adorno, una sola voz de color tecnico. El sitio se siente como un instrumento bien calibrado: ordenado, medido, confiable. Fotografia real de Syscore (equipos, racks, camaras, equipo en sitio), nunca ilustracion generica ni stock de oficina.

## Color (6 roles + 1 acento)
| Rol | Token | Valor |
|---|---|---|
| Lienzo | `--sc-canvas` | #0D0F12 |
| Superficie | `--sc-surface` | #161A20 |
| Linea | `--sc-line` | #2A313B |
| Texto | `--sc-ink` | #EEF1F4 |
| Texto suave | `--sc-ink-soft` | #9AA5B1 |
| Estado/enfasis neutro | `--sc-mute` | #5B6673 |
| **Acento tecnico (unico)** | `--sc-accent` | #FFB000 (ambar de señalizacion) |

Texto sobre acento: `#0D0F12`. Sin degradados. Sombras con desplazamiento y desenfoque, nunca halos de color.

## Tipografia (2 familias)
- Display: familia con caracter tecnico, grotesca condensada o semicondensada (candidata: Archivo Narrow / Barlow Condensed). Jamas Inter ni Roboto.
- Texto/datos: sans neutra legible (candidata: IBM Plex Sans).
- Escala con ritmo de 4px; titulares densos, interlineado ajustado; cuerpo 16 a 18px.

## Composicion
- Cuadricula visible y estricta; alineacion a izquierda como norma, centro solo por decision.
- Filetes finos (`--sc-line`) en lugar de tarjetas. Sin tarjetas anidadas.
- Datos tecnicos como tablas y especificaciones reales, sin cifras inventadas.
- Fotos reales con recorte editorial; si no hay foto, se deja el espacio con intencion.

## Movimiento (scroll-craft)
Movimiento con proposito: revelar proceso, no decorar. Todo animado desde `--sc-p`. Respeta `prefers-reduced-motion`: la composicion estatica debe leerse completa.

## Voz
Directa, tecnica, en espanol de Colombia. Un rotulo de accion unico: "Escribir por WhatsApp". Sin superlativos vacios.
