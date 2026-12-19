# albion-companion

Aplicación de escritorio en Rust (eframe/egui) para **Albion Online**: arbitraje de precios entre ciudades, calculadora de crafteo, refinado y cocina, y consulta de jugadores, gremios y muertes recientes.

> Proyecto de fans. No tiene relación con Sandbox Interactive GmbH ni está respaldado por ella. *Albion Online* es marca de sus propietarios.

## Qué hace

La barra superior fija el **servidor** (América/West, Asia/East, Europa), si tienes **premium** (impuesto 4 % frente a 8 %) y la **antigüedad máxima de los datos** en horas: los precios más viejos se ignoran. El botón *Actualizar datos de ítems* vuelve a descargar nombres y recetas.

- **Precios**: filtra por texto y tier, elige modo *orden de venta* o *instantáneo* y obtén la mejor ruta de compra y venta por ítem entre las 7 ciudades y el Black Market, con ganancia, margen y edad del dato.
- **Calculadora**:
  - *Refinado*: tablones, barras de metal, cuero, tela y bloques de piedra, T2–T8.
  - *Cocina*: todas las comidas (`_MEAL_`).
  - *Búsqueda*: cualquier ítem con receta.
  - Elige ciudad de compra de materiales y de venta, RRR % (con atajos) y tarifa de estación. Pasa el ratón sobre un ítem para ver su receta.
- **PvP**: busca un jugador o gremio (fama de kills y muertes, ratio) y consulta las últimas muertes del servidor, filtrables por jugador o gremio.

## Fuentes de datos

| Dato | Fuente |
|---|---|
| Precios | [Albion Data Project](https://www.albion-online-data.com/) (`/api/v2/stats/prices`) |
| Jugadores, gremios y muertes | API oficial `gameinfo` del servidor elegido (`/search`, `/events`) |
| Nombres y recetas | [ao-data/ao-bin-dumps](https://github.com/ao-data/ao-bin-dumps) (`items.txt`, `items.json`) |

Nombres y recetas se guardan 7 días en `%APPDATA%\AlbionCompanion`, junto con tus ajustes (servidor, premium, antigüedad, ciudades, RRR y tarifa), que se recuerdan al cerrar la app.

## Impuestos y RRR

- Impuesto de mercado: **4 %** con premium, **8 %** sin él.
- Tarifa de listado de una orden de venta: **2,5 %** (no se paga al vender instantáneamente ni en el Black Market, que solo compra al instante).
- Comprar se hace al precio de venta más bajo de la ciudad; vender instantáneo, a la mayor orden de compra.
- **RRR** (retorno de recursos) configurable; atajos: 15,2 % base, 24,8 % con bonus de ciudad, 43,5 % con enfoque. Solo se devuelve la parte de los recursos retornables (artefactos y similares no retornan).
- Coste neto = materiales − retorno + tarifa de estación. Ganancia = venta neta × cantidad − coste neto.

## Limitaciones

- Solo ítems base, **sin encantamiento** (`@1`…) y de **calidad normal**.
- Los precios son **colaborativos** (Albion Data Project): dependen de que otros jugadores suban datos, pueden faltar o estar desactualizados. Verifica en el juego antes de invertir.
- No calcula bonus de enfoque, especialización ni coste de estación por ítem; el RRR y la tarifa se introducen a mano.
- La lista de muertes recientes trae solo las últimas 50 del servidor, no el historial de un jugador.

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
