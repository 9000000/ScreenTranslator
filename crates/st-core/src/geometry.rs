use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    pub const fn is_valid(&self) -> bool {
        self.width > 0 && self.height > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn left(&self) -> i32 {
        self.x
    }

    pub const fn top(&self) -> i32 {
        self.y
    }

    /// Inclusive right coordinate (matches Qt QRect::right() = x + width - 1).
    pub const fn right(&self) -> i32 {
        self.x + self.width - 1
    }

    /// Inclusive bottom coordinate (matches Qt QRect::bottom() = y + height - 1).
    pub const fn bottom(&self) -> i32 {
        self.y + self.height - 1
    }

    pub const fn contains(&self, p: Point) -> bool {
        p.x >= self.left() && p.x <= self.right() && p.y >= self.top() && p.y <= self.bottom()
    }
}

/// Computes the top-left position for placing a window of `size` anchored near `corner`
/// while staying inside `bound_rect`. Exact port of `service::geometry::cornerAtPoint`.
pub fn corner_at_point(corner: Point, size: Size, bound_rect: Rect) -> Point {
    let clamped = if bound_rect.contains(corner) {
        corner
    } else {
        Point::new(
            corner.x.clamp(bound_rect.left(), bound_rect.right()),
            corner.y.clamp(bound_rect.top(), bound_rect.bottom()),
        )
    };

    let zero_x = clamped.x - bound_rect.left();
    let zero_y = clamped.y - bound_rect.top();
    let bound_width = bound_rect.width;
    let bound_height = bound_rect.height;

    let rx = if bound_width <= size.width {
        0
    } else if bound_width - zero_x >= size.width {
        zero_x
    } else if zero_x >= size.width {
        zero_x - size.width + 1
    } else if zero_x >= bound_width / 2 {
        0
    } else {
        bound_width - size.width + 1
    };

    let ry = if bound_height <= size.height {
        0
    } else if bound_height - zero_y >= size.height {
        zero_y
    } else if zero_y >= size.height {
        zero_y - size.height + 1
    } else if zero_y >= bound_height / 2 {
        0
    } else {
        bound_height - size.height + 1
    };

    Point::new(rx + bound_rect.left(), ry + bound_rect.top())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corner_at_point_matches_qt_tests() {
        // outside
        assert_eq!(
            Point::new(10, 10),
            corner_at_point(Point::new(0, 0), Size::new(10, 10), Rect::new(10, 10, 50, 50))
        );
        assert_eq!(
            Point::new(50, 50),
            corner_at_point(
                Point::new(200, 200),
                Size::new(10, 10),
                Rect::new(10, 10, 50, 50)
            )
        );
        assert_eq!(
            Point::new(50, 20),
            corner_at_point(
                Point::new(200, 20),
                Size::new(10, 10),
                Rect::new(10, 10, 50, 50)
            )
        );

        // top left
        assert_eq!(
            Point::new(10, 10),
            corner_at_point(
                Point::new(10, 10),
                Size::new(10, 10),
                Rect::new(0, 0, 100, 100)
            )
        );
        // top right
        assert_eq!(
            Point::new(86, 10),
            corner_at_point(
                Point::new(95, 10),
                Size::new(10, 10),
                Rect::new(0, 0, 100, 100)
            )
        );
        // bottom left
        assert_eq!(
            Point::new(10, 86),
            corner_at_point(
                Point::new(10, 95),
                Size::new(10, 10),
                Rect::new(0, 0, 100, 100)
            )
        );
        // bottom right
        assert_eq!(
            Point::new(86, 86),
            corner_at_point(
                Point::new(95, 95),
                Size::new(10, 10),
                Rect::new(0, 0, 100, 100)
            )
        );
    }
}
