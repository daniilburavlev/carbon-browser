use std::sync::Arc;

use crate::command::{build_display_commands, build_display_list, build_viewport_list};
use common::point::Point;
use dom::layout::{NodeId, PageLayout};
use valo::{DisplayList, FontCollection};

pub(crate) const STEP: f32 = 100.0;
pub(crate) const LINE: f32 = 40.0;

const TOLERANCE: f32 = 0.001;

pub(crate) struct Page {
    layout: PageLayout,
    content_width: f32,
    content_height: f32,
    x_offset: f32,
    y_offset: f32,
    viewport_width: f32,
    viewport_height: f32,
    scale_factor: f32,
    content: Option<Arc<DisplayList>>,
    frame: Option<Arc<DisplayList>>,
}

impl Page {
    pub(crate) fn new(layout: PageLayout, viewport: (f32, f32)) -> Self {
        let root = layout.root();
        let (content_width, content_height) = content_extent(&layout, root);
        Self {
            layout,
            content_width,
            content_height,
            x_offset: 0.0,
            y_offset: 0.0,
            viewport_width: viewport.0.max(1.0),
            viewport_height: viewport.1.max(1.0),
            scale_factor: 1.0,
            content: None,
            frame: None,
        }
    }

    pub(crate) fn set_viewport(&mut self, viewport: (f32, f32)) -> bool {
        self.viewport_width = viewport.0.max(1.0);
        self.viewport_height = viewport.1.max(1.0);
        let (x, y) = (self.x_offset, self.y_offset);
        self.set_offset(x, y)
    }

    pub(crate) fn rebuild(&mut self, fonts: &mut FontCollection, scale_factor: f32) {
        let commands = build_display_commands(&self.layout);
        self.content = Some(Arc::new(build_display_list(&commands, fonts, scale_factor)));
        self.scale_factor = scale_factor;
        let (x, y) = (self.x_offset, self.y_offset);
        self.set_offset(x, y);
        self.frame = None;
    }

    pub(crate) fn display_list(&mut self) -> Option<Arc<DisplayList>> {
        if self.frame.is_none() {
            let content = Arc::clone(self.content.as_ref()?);
            let frame = build_viewport_list(
                &content,
                (
                    self.x_offset * self.scale_factor,
                    self.y_offset * self.scale_factor,
                ),
                (
                    self.viewport_width * self.scale_factor,
                    self.viewport_height * self.scale_factor,
                ),
            );
            self.frame = Some(Arc::new(frame));
        }
        self.frame.clone()
    }

    pub(crate) fn scroll_by(&mut self, dx: f32, dy: f32) -> bool {
        let (x, y) = (self.x_offset + dx, self.y_offset + dy);
        self.set_offset(x, y)
    }

    pub(crate) fn move_down(&mut self) -> bool {
        self.scroll_by(0.0, STEP)
    }

    pub(crate) fn move_up(&mut self) -> bool {
        self.scroll_by(0.0, -STEP)
    }

    pub(crate) fn move_left(&mut self) -> bool {
        self.scroll_by(-STEP, 0.0)
    }

    pub(crate) fn move_right(&mut self) -> bool {
        self.scroll_by(STEP, 0.0)
    }

    pub(crate) fn max_scroll_x(&self) -> f32 {
        (self.content_width - self.viewport_width).max(0.0)
    }

    pub(crate) fn max_scroll_y(&self) -> f32 {
        (self.content_height - self.viewport_height).max(0.0)
    }

    pub(crate) fn click(&self, point: Point) {
        if let Some(layout) = self.layout.find_by_position(point, self.scale_factor) {
            tracing::info!("clicked: {:?}", layout);
        }
    }

    fn set_offset(&mut self, x: f32, y: f32) -> bool {
        let x = if x.is_finite() { x } else { self.x_offset };
        let y = if y.is_finite() { y } else { self.y_offset };
        let x = x.clamp(0.0, self.max_scroll_x());
        let y = y.clamp(0.0, self.max_scroll_y());
        if (x - self.x_offset).abs() < TOLERANCE && (y - self.y_offset).abs() < TOLERANCE {
            return false;
        }
        self.x_offset = x;
        self.y_offset = y;
        self.frame = None;
        true
    }
}

fn content_extent(page: &PageLayout, id: NodeId) -> (f32, f32) {
    let Some(layout_box) = page.get(id) else {
        return (0.0, 0.0);
    };
    let border_box = layout_box.dimensions.border_box();
    let mut extent = (
        border_box.x + border_box.width,
        border_box.y + border_box.height,
    );
    for child in page.children(id) {
        let child = content_extent(page, *child);
        extent = (extent.0.max(child.0), extent.1.max(child.1));
    }
    (extent.0.max(0.0), extent.1.max(0.0))
}
