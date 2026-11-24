use crate::layout::{edge_sizes::EdgeSizes, rectangle::Rectangle};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dimensions {
    pub content: Rectangle,
    pub full: Rectangle,
    pub padding: EdgeSizes,
    pub border: EdgeSizes,
    pub margin: EdgeSizes,
}

impl Dimensions {
    pub fn viewport(width: f32, height: f32) -> Self {
        Self {
            full: Rectangle {
                x: 0f32,
                y: 0f32,
                width,
                height,
            },
            ..Default::default()
        }
    }

    pub fn padding_box(self) -> Rectangle {
        self.full.expanded_by(self.padding)
    }

    pub fn border_box(self) -> Rectangle {
        self.padding_box().expanded_by(self.border)
    }

    pub fn margin_box(self) -> Rectangle {
        self.border_box().expanded_by(self.margin)
    }
}
