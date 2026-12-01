use crate::model::Artwork;

// Match WPF UniformToFill: preserve aspect ratio and crop around the center.
// Area filtering avoids losing fine details when a 96px thumbnail becomes 27px.
pub fn cover_pixels(image: &Artwork, width: u32, height: u32) -> Vec<u8> {
    if width == 0
        || height == 0
        || width > 1024
        || height > 1024
        || image.width == 0
        || image.height == 0
        || image.pixels.len() < image.width as usize * image.height as usize * 4
    {
        return Vec::new();
    }
    let scale = (image.width as f64 / width as f64).min(image.height as f64 / height as f64);
    let offset_x = (image.width as f64 - width as f64 * scale) / 2.;
    let offset_y = (image.height as f64 - height as f64 * scale) / 2.;
    let mut output = vec![0; width as usize * height as usize * 4];
    for y in 0..height {
        for x in 0..width {
            let (x0, y0) = (offset_x + x as f64 * scale, offset_y + y as f64 * scale);
            let (x1, y1) = (x0 + scale, y0 + scale);
            let mut sum = [0.; 4];
            let area = scale * scale;
            for sy in y0.floor() as u32..(y1.ceil() as u32).min(image.height) {
                for sx in x0.floor() as u32..(x1.ceil() as u32).min(image.width) {
                    let weight = (x1.min(sx as f64 + 1.) - x0.max(sx as f64)).max(0.)
                        * (y1.min(sy as f64 + 1.) - y0.max(sy as f64)).max(0.);
                    let at = (sy as usize * image.width as usize + sx as usize) * 4;
                    let a = image.pixels[at + 3] as f64 / 255.;
                    for c in 0..3 {
                        sum[c] += image.pixels[at + c] as f64 * a * weight;
                    }
                    sum[3] += image.pixels[at + 3] as f64 * weight;
                }
            }
            let at = (y as usize * width as usize + x as usize) * 4;
            for c in 0..4 {
                output[at + c] = (sum[c] / area).round().clamp(0., 255.) as u8;
            }
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fine_details_are_averaged_not_discarded() {
        let a = Artwork {
            width: 2,
            height: 2,
            pixels: vec![
                0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255,
            ],
            ..Default::default()
        };
        assert_eq!(cover_pixels(&a, 1, 1), vec![128, 128, 128, 255]);
    }
    #[test]
    fn wide_cover_is_cropped_not_squeezed() {
        let a = Artwork {
            width: 3,
            height: 1,
            pixels: vec![0, 0, 255, 255, 0, 255, 0, 255, 255, 0, 0, 255],
            ..Default::default()
        };
        assert_eq!(cover_pixels(&a, 1, 1), vec![0, 255, 0, 255]);
    }
    #[test]
    fn transparency_is_premultiplied_without_color_halos() {
        let a = Artwork {
            width: 1,
            height: 1,
            pixels: vec![0, 0, 255, 128],
            ..Default::default()
        };
        assert_eq!(cover_pixels(&a, 1, 1), vec![0, 0, 128, 128]);
    }
}
