use rstar::{AABB, RTreeObject};

use crate::layout::{NodeId, rectangle::Rectangle};

#[derive(Clone, Debug, Default)]
pub struct PageArea {
    pub node_id: NodeId,
    pub level: i32,
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl PageArea {
    pub fn new(node_id: NodeId, level: i32, rectangle: Rectangle) -> Self {
        Self {
            node_id,
            level,
            min: [rectangle.x, rectangle.y],
            max: [
                rectangle.x + rectangle.width,
                rectangle.y + rectangle.height,
            ],
        }
    }
}

impl RTreeObject for PageArea {
    type Envelope = AABB<[f32; 2]>;

    fn envelope(&self) -> Self::Envelope {
        AABB::from_corners(self.min, self.max)
    }
}
