//! Cells of one height in rows, of which only those in view are built: a list of hundreds
//! of apps scrolls as fast as one of ten.

use std::panic::Location;

use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Style, Window, point, px, relative, size,
};

type Cell = Box<dyn FnMut(usize, &mut Window, &mut App) -> AnyElement>;

/// How the cells stand in a row.
#[derive(Clone, Copy)]
pub enum Columns {
    /// One, as wide as the list.
    One,
    /// This many, sharing the width.
    Shared(u16),
    /// As many of this width as fit, from the left.
    Fitting(f32),
}

pub struct BaseLazyGrid {
    count: usize,
    columns: Columns,
    height: f32,
    gap: f32,
    cell: Cell,
}

impl BaseLazyGrid {
    /// `cell` builds the one at an index, `height` high.
    pub fn new(
        count: usize,
        columns: Columns,
        height: f32,
        gap: f32,
        cell: impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> BaseLazyGrid {
        BaseLazyGrid {
            count,
            columns,
            height,
            gap,
            cell: Box::new(cell),
        }
    }
}

/// How many stand side by side in a list this wide.
fn across(columns: Columns, width: Pixels, gap: f32) -> usize {
    match columns {
        Columns::One => 1,
        Columns::Shared(n) => usize::from(n.max(1)),
        // A whole number of cells, at least one.
        Columns::Fitting(cell) => {
            ((f32::from(width) + gap) / (cell + gap)).floor().max(1.) as usize
        }
    }
}

impl IntoElement for BaseLazyGrid {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for BaseLazyGrid {
    type RequestLayoutState = ();
    type PrepaintState = Vec<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let (count, columns, height, gap) = (self.count, self.columns, self.height, self.gap);
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let layout = window.request_measured_layout(style, move |known, available, _, _| {
            let width = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(width) => width,
                _ => px(0.),
            });
            let rows = count.div_ceil(across(columns, width, gap));
            let tall = (rows as f32 * (height + gap) - gap).max(0.);
            size(width, px(tall))
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let across = across(self.columns, bounds.size.width, self.gap);
        let step = self.height + self.gap;
        // What the scrolling around it lets be seen, and one row beyond each end.
        let mask = window.content_mask().bounds;
        let first = ((f32::from(mask.top() - bounds.top()) / step).floor() - 1.).max(0.);
        let last = ((f32::from(mask.bottom() - bounds.top()) / step).ceil() + 1.).max(0.);
        let shown = (first as usize * across)..(last as usize * across).min(self.count);
        let gaps = self.gap * (across - 1) as f32;
        let width = match self.columns {
            Columns::Fitting(cell) => px(cell),
            _ => (bounds.size.width - px(gaps)) / across as f32,
        };
        let room = size(
            AvailableSpace::Definite(width),
            AvailableSpace::Definite(px(self.height)),
        );
        shown
            .map(|index| {
                let mut element = (self.cell)(index, window, cx);
                element.layout_as_root(room, window, cx);
                let at = point(
                    (width + px(self.gap)) * (index % across) as f32,
                    px(step * (index / across) as f32),
                );
                element.prepaint_at(bounds.origin + at, window, cx);
                element
            })
            .collect()
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        shown: &mut Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for element in shown {
            element.paint(window, cx);
        }
    }
}
