use everyrust_ui::prelude::*;

/// A card in [`app_bento`].
pub enum Tile<Event> {
    /// One column.
    Small(Card<Event>),
    /// Two columns.
    Wide(Card<Event>),
}

impl<Event> Tile<Event> {
    const fn columns(&self) -> u8 {
        match self {
            Self::Small(_) => 1,
            Self::Wide(_) => 2,
        }
    }
}

/// Cards of different widths that fill every row: two columns, or four in a wide window.
///
/// To leave no holes, a small tile can move up in front of a wide one, and the last tile
/// of a row can become wider.
///
/// ```ignore
/// // In `lib.rs`, with `width` before `theme`:
/// // export_app!(…, width = Event::WidthChanged, theme = theme::theme());
/// // In the model: width: Width
/// // In the events: WidthChanged(Width), StockPressed
/// // In `update`: Event::WidthChanged(width) => model.width = width,
///
/// app_bento(
///     model.width,
///     [
///         Tile::Wide(Card::new(Text::new("Today").title())),
///         Tile::Small(Card::new(Text::new("3 orders"))),
///         Tile::Small(Card::new(Text::new("Stock")).on_press("Stock", Event::StockPressed)),
///     ],
/// )
/// ```
pub fn app_bento<Event: Clone + Send + Sync + 'static>(
    width: Width,
    tiles: impl IntoIterator<Item = Tile<Event>>,
) -> Grid<Event> {
    let columns = if width.is_wide() { 4 } else { 2 };
    let mut tiles: Vec<Tile<Event>> = tiles.into_iter().collect();
    let mut grid = Grid::new(columns);
    let mut free = columns;
    while let Some(next) = tiles.iter().position(|tile| tile.columns() <= free) {
        let tile = tiles.remove(next);
        let mut span = tile.columns();
        if !tiles.iter().any(|tile| tile.columns() <= free - span) {
            // Nothing fits next to it.
            span = free;
        }
        let (Tile::Small(card) | Tile::Wide(card)) = tile;
        grid = grid.wide(span, card);
        free -= span;
        if free == 0 {
            free = columns;
        }
    }
    grid
}
