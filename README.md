# albion-companion

Aplicación de escritorio en Rust (eframe/egui) para **Albion Online**: arbitraje de precios entre ciudades, calculadora de crafteo, refinado y cocina, y consulta de jugadores, gremios y muertes recientes.

> Proyecto de fans. No tiene relación con Sandbox Interactive GmbH ni está respaldado por ella. *Albion Online* es marca de sus propietarios.

![Precios, tema claro](docs/precios-claro.png)
![Tema oscuro](docs/tema-oscuro.png)

## Qué hace

Tema claro u oscuro con un botón arriba a la derecha. La barra superior fija el **servidor** (América/West, Asia/East, Europa), si tienes **premium** (impuesto 4 % frente a 8 %) y la **antigüedad máxima de los datos** en horas: los precios más viejos se ignoran. El botón *Actualizar datos de ítems* vuelve a descargar nombres y recetas.

- **Precios**: filtra por texto, tier, encantamiento (.1–.4) y calidad (Normal a Obra maestra), elige modo *orden de venta* o *instantáneo* y obtén la mejor ruta de compra y venta por ítem entre las 7 ciudades y el Black Market, con ganancia, margen y edad del dato.
- **Calculadora**:
  - Opciones de resultado: solo rentables y orden por beneficio o margen.
  - *Refinado*: tablones, barras de metal, cuero, tela y bloques de piedra, T2–T8, también encantados (.1–.4).
  - *Cocina*: todas las comidas (`_MEAL_`).
  - *Equipamiento*: armas, mano secundaria, cabeza, pechera, botas, capas, mochilas y herramientas, por tier y encantamiento, con los materiales no retornables (artefactos) ya descontados del RRR. Ideal para vender en el Black Market.
  - *Búsqueda*: cualquier ítem con receta, base o encantado (con materiales `_LEVELn@n`).
  - Elige ciudad de compra de materiales y de venta, RRR % (con atajos) y tarifa de estación. Pasa el ratón sobre un ítem para ver su receta.
- **PvP**: busca un jugador o gremio (fama de kills y muertes, ratio), abre el **historial** reciente de un jugador (kills y muertes, 25 de cada tipo) y consulta las últimas muertes del servidor, filtrables por jugador o gremio.

## Fuentes de datos

| Dato | Fuente |
|---|---|
| Precios | [Albion Data Project](https://www.albion-online-data.com/) (`/api/v2/stats/prices`) |
| Jugadores, gremios y muertes | API oficial `gameinfo` del servidor elegido (`/search`, `/events`) |
| Nombres y recetas | [ao-data/ao-bin-dumps](https://github.com/ao-data/ao-bin-dumps) (`items.txt`, `items.json`) |

Nombres y recetas se guardan 7 días en `%APPDATA%\AlbionCompanion`, junto con tus ajustes (servidor, premium, antigüedad, ciudades, RRR, tarifa y tema), que se recuerdan al cerrar la app.

## Impuestos y RRR

- Impuesto de mercado: **4 %** con premium, **8 %** sin él.
- Tarifa de listado de una orden de venta: **2,5 %** (no se paga al vender instantáneamente ni en el Black Market, que solo compra al instante).
- Comprar se hace al precio de venta más bajo de la ciudad; vender instantáneo, a la mayor orden de compra.
- **RRR** (retorno de recursos) configurable; atajos: 15,2 % base, 24,8 % con bonus de ciudad, 43,5 % con enfoque. Solo se devuelve la parte de los recursos retornables (artefactos y similares no retornan).
- Coste neto = materiales − retorno + tarifa de estación. Ganancia = venta neta × cantidad − coste neto.

## Limitaciones

- El crafteo calcula materiales y producto de **calidad normal** (la calidad al fabricar es aleatoria). La calidad solo se elige en la pestaña Precios.
- Los ítems encantados sin precio publicado en la zona no aparecen; en ellos el volumen de datos suele ser menor.
- Los precios son **colaborativos** (Albion Data Project): dependen de que otros jugadores suban datos, pueden faltar o estar desactualizados. Verifica en el juego antes de invertir.
- No calcula bonus de enfoque, especialización ni coste de estación por ítem; el RRR y la tarifa se introducen a mano.
- La lista de muertes recientes trae solo las últimas 50 del servidor; el historial de un jugador, las últimas 25 kills y 25 muertes.

## Descargar

El `.exe` para Windows está en [Releases](https://github.com/VicenteAGP/albion-companion/releases). No necesita instalación.

## Compilar y ejecutar

Requiere [Rust](https://rustup.rs/) estable.

```powershell
cargo run --release
cargo test
cargo test -- --ignored   # prueba contra las APIs reales
cargo clippy --all-targets
```

## Créditos

Desarrollado por VicenteAGP con la ayuda de Claude Code. Datos: Albion Data Project y ao-bin-dumps.

## Licencia

[MIT](LICENSE)
