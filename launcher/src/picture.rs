//! The pictures of the programs: cut to what they show, made small, and their main colour.

/// The widest an icon is kept, in pixels. Enough for the largest one on screen.
const WIDEST: usize = 160;

/// Red, green, blue and how solid, line after line.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 4]>,
}

impl Picture {
    /// Without the empty space around: Windows puts a small icon in the corner of a large empty picture.
    /// None if there is nothing to see.
    pub fn tidy(self) -> Option<Self> {
        let seen = |i: usize| self.pixels[i][3] > 8;
        let columns: Vec<usize> = (0..self.width).filter(|x| (0..self.height).any(|y| seen(y * self.width + x))).collect();
        let lines: Vec<usize> = (0..self.height).filter(|y| (0..self.width).any(|x| seen(y * self.width + x))).collect();
        let (left, right, top, bottom) = (*columns.first()?, *columns.last()?, *lines.first()?, *lines.last()?);
        // Kept square, with what is seen in the middle.
        let (width, height) = (right - left + 1, bottom - top + 1);
        let side = width.max(height);
        let (dx, dy) = ((side - width) / 2, (side - height) / 2);
        let mut pixels = vec![[0; 4]; side * side];
        for y in 0..height {
            let from = (top + y) * self.width + left;
            let to = (dy + y) * side + dx;
            pixels[to..to + width].copy_from_slice(&self.pixels[from..from + width]);
        }
        Some(Self { width: side, height: side, pixels }.shrink())
    }

    fn shrink(self) -> Self {
        let step = self.width.div_ceil(WIDEST);
        if step < 2 {
            return self;
        }
        let (width, height) = (self.width / step, self.height / step);
        let average = |i: usize| {
            let (x, y) = (i % width * step, i / width * step);
            let mut sum = [0u32; 4];
            for pixel in (y..y + step).flat_map(|y| &self.pixels[y * self.width + x..y * self.width + x + step]) {
                let solid = u32::from(pixel[3]);
                (0..3).for_each(|c| sum[c] += u32::from(pixel[c]) * solid);
                sum[3] += solid;
            }
            let solid = sum[3].max(1);
            [sum[0] / solid, sum[1] / solid, sum[2] / solid, sum[3] / (step * step) as u32].map(|value| value as u8)
        };
        Self { width, height, pixels: (0..width * height).map(average).collect() }
    }

    /// The colour that one remembers, rather than the average, which is always a brown. Grey icons have none.
    pub fn colour(&self) -> Option<[u8; 3]> {
        let mut families = [(0u64, [0u64; 3]); 12];
        for &[r, g, b, a] in &self.pixels {
            let (most, least) = (r.max(g).max(b), r.min(g).min(b));
            let vivid = u64::from(most - least);
            if a < 128 || vivid < 40 {
                continue;
            }
            let family = &mut families[(hue(r, g, b) * 12.0) as usize % 12];
            family.0 += vivid;
            [r, g, b].iter().zip(&mut family.1).for_each(|(&value, sum)| *sum += u64::from(value) * vivid);
        }
        let (weight, sum) = families.into_iter().max_by_key(|family| family.0)?;
        // A few coloured dots do not make a colour.
        (weight > self.pixels.len() as u64 * 3).then(|| sum.map(|value| (value / weight) as u8))
    }
}

/// From 0 to 1, starting at red.
fn hue(r: u8, g: u8, b: u8) -> f32 {
    let [r, g, b] = [r, g, b].map(f32::from);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let turn = if most == r { (g - b) / (most - least) } else if most == g { 2.0 + (b - r) / (most - least) } else { 4.0 + (r - g) / (most - least) };
    (turn / 6.0).rem_euclid(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square of one colour in the corner of an empty picture.
    fn corner(size: usize, square: usize, colour: [u8; 4]) -> Picture {
        let pixels = (0..size * size).map(|i| if i % size < square && i / size < square { colour } else { [0; 4] }).collect();
        Picture { width: size, height: size, pixels }
    }

    #[test]
    fn cuts_what_is_empty() {
        let picture = corner(256, 48, [200, 30, 30, 255]).tidy().unwrap();
        assert_eq!((picture.width, picture.height), (48, 48));
        assert!(picture.pixels.iter().all(|pixel| pixel[3] == 255));
        assert!(corner(16, 0, [0; 4]).tidy().is_none());
    }

    #[test]
    fn shrinks_without_dark_edges() {
        let picture = corner(256, 256, [200, 30, 30, 255]).tidy().unwrap();
        assert_eq!((picture.width, picture.pixels[0]), (128, [200, 30, 30, 255]));
        let mut half = corner(256, 256, [200, 30, 30, 255]);
        half.pixels[1] = [0; 4];
        assert_eq!(half.tidy().unwrap().pixels[0], [200, 30, 30, 191]);
    }

    #[test]
    fn finds_the_colour() {
        assert_eq!(corner(32, 20, [200, 30, 30, 255]).colour(), Some([200, 30, 30]));
        assert_eq!(corner(32, 32, [120, 120, 120, 255]).colour(), None);
        assert_eq!(corner(32, 2, [200, 30, 30, 255]).colour(), None);
        // A little more blue than red gives blue, not purple.
        let mut two = corner(32, 32, [20, 40, 220, 255]);
        two.pixels[..400].fill([220, 40, 20, 255]);
        assert_eq!(two.colour(), Some([20, 40, 220]));
    }
}
