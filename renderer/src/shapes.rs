use crate::vertex::{ToVertices, Vertex, px_to_position};

// rgb_color = ((srgb_color / 255 + 0.055) / 1.055) ^ 2.4
#[derive(Clone, Copy, Debug)]
pub enum Color {
    Rgb(f32, f32, f32),
}

impl Color {
    pub const RED: Self = Self::Rgb(1.0, 0.0, 0.0);

    pub(crate) fn to_vertex_color(self) -> [f32; 3] {
        match self {
            Self::Rgb(r, g, b) => [r, g, b],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    fn to_position(self, width: f32, height: f32) -> Self {
        let x = -px_to_position(width, self.x);
        let y = px_to_position(height, self.y);
        Self::new(x, y)
    }
}

pub(crate) trait ToPoints {
    fn to_points(&self) -> Vec<Point>;
}

#[derive(Copy, Clone, Debug)]
pub struct Rectangle {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub color: Color,
}

impl Rectangle {
    pub fn new(x: f32, y: f32, width: f32, height: f32, color: Color) -> Self {
        Self {
            x,
            y,
            width,
            height,
            color,
        }
    }
}

impl ToPoints for Rectangle {
    /// Points bottom-left, bottom-right, top-right, top-left
    fn to_points(&self) -> Vec<Point> {
        vec![
            Point::new(self.x, self.y + self.height),
            Point::new(self.x + self.width, self.y + self.height),
            Point::new(self.x + self.width, self.y),
            Point::new(self.x, self.y),
        ]
    }
}

impl ToVertices for Rectangle {
    fn to_vertices(&self, width: f32, height: f32) -> Vec<Vertex> {
        let color = self.color.to_vertex_color();
        self.to_points()
            .into_iter()
            .map(|point| point.to_position(width, height))
            .map(|point| Vertex::new([point.x, point.y, 0.0], color))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_transform_rectangle_to_vertices() {
        let rectangle = Rectangle::new(0.0, 0.0, 10.0, 10.0, Color::RED);
        let vertices = rectangle.to_vertices(100.0, 100.0);
        println!("{:?}", vertices);
    }
}
