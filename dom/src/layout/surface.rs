use rstar::{AABB, RTreeObject};

use crate::layout::{BoxType, LayoutBox, NodeId};

#[derive(Clone, Debug, Default)]
pub struct PageArea {
    pub node_id: NodeId,
    pub level: i32,
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl PageArea {
    pub fn new(node_id: NodeId, layout: &LayoutBox) -> Option<Self> {
        if matches!(layout.box_type, BoxType::Anonymous) {
            return None;
        }
        let level = layout.level;
        let rectangle = layout.dimensions.padding_box();
        if rectangle.width == 0f32 && rectangle.height == 0f32 {
            return None;
        }
        let area = Self {
            node_id,
            level,
            min: [rectangle.x, rectangle.y],
            max: [
                rectangle.x + rectangle.width,
                rectangle.y + rectangle.height,
            ],
        };
        Some(area)
    }
}

impl RTreeObject for PageArea {
    type Envelope = AABB<[f32; 2]>;

    fn envelope(&self) -> Self::Envelope {
        AABB::from_corners(self.min, self.max)
    }
}
