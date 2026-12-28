//! Where the widget goes on a screen, in the pixels of that screen.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[cfg(any(windows, test))]
impl Area {
    /// The same place at another size. The corner nearest to a corner of the screen stays where it is.
    pub fn resized(self, width: i32, height: i32, screen: Area) -> Area {
        let right = 2 * self.x + self.width > 2 * screen.x + screen.width;
        let low = 2 * self.y + self.height > 2 * screen.y + screen.height;
        Area {
            x: if right { self.x + self.width - width } else { self.x },
            y: if low { self.y + self.height - height } else { self.y },
            width,
            height,
        }
        .within(screen)
    }

    /// Moved as little as it takes to be on the screen. What is too large keeps its top left on it.
    pub fn within(self, screen: Area) -> Area {
        Area {
            x: self.x.min(screen.x + screen.width - self.width).max(screen.x),
            y: self.y.min(screen.y + screen.height - self.height).max(screen.y),
            ..self
        }
    }

    pub fn holds_middle_of(self, other: Area) -> bool {
        let (x, y) = (other.x + other.width / 2, other.y + other.height / 2);
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { x: 0, y: 0, width: 1920, height: 1040 };

    fn area(x: i32, y: i32, width: i32, height: i32) -> Area {
        Area { x, y, width, height }
    }

    #[test]
    fn it_opens_away_from_its_corner() {
        for (small, open) in [
            (area(1608, 4, 308, 240), area(1512, 4, 404, 690)),
            (area(4, 4, 308, 240), area(4, 4, 404, 690)),
            (area(1608, 796, 308, 240), area(1512, 346, 404, 690)),
            // Near the middle there is no room above or below, so it gives way.
            (area(1608, 390, 308, 240), area(1512, 350, 404, 690)),
        ] {
            assert_eq!(small.resized(404, 690, SCREEN), open);
        }
    }

    #[test]
    fn a_place_off_the_screen_comes_back_onto_it() {
        assert_eq!(area(3000, -50, 308, 240).within(SCREEN), area(1612, 0, 308, 240));
        assert_eq!(area(100, 100, 308, 2000).within(SCREEN), area(100, 0, 308, 2000));
        assert!(!SCREEN.holds_middle_of(area(1900, 0, 308, 240)));
    }
}
