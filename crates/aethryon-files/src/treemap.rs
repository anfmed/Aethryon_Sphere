//! Squarified treemap layout (Bruls, Huizing and van Wijk).
use aethryon_ui::Rect;

fn worst(row: &[f32], side: f32) -> f32 {
    let sum: f32 = row.iter().sum();
    let (min, max) = row
        .iter()
        .fold((f32::MAX, 0.0f32), |(a, b), &v| (a.min(v), b.max(v)));
    (side * side * max / (sum * sum)).max(sum * sum / (side * side * min))
}

/// One rectangle per weight, in order. Weights should be sorted, largest first.
pub fn layout(weights: &[u64], area: Rect) -> Vec<Rect> {
    let total: u64 = weights.iter().sum();
    if total == 0 {
        return vec![Rect::default(); weights.len()];
    }
    let scale = area.w * area.h / total as f32;
    let sizes: Vec<f32> = weights
        .iter()
        .map(|&w| (w as f32 * scale).max(0.01))
        .collect();
    let mut out = Vec::with_capacity(sizes.len());
    let mut free = area;
    let mut start = 0;
    while start < sizes.len() {
        let side = free.w.min(free.h).max(1.0);
        let mut end = start + 1;
        while end < sizes.len()
            && worst(&sizes[start..=end], side) <= worst(&sizes[start..end], side)
        {
            end += 1;
        }
        let sum: f32 = sizes[start..end].iter().sum();
        let wide = free.w >= free.h;
        let thickness = sum / side;
        let mut along = 0.0;
        for &size in &sizes[start..end] {
            let length = size / thickness;
            out.push(if wide {
                Rect::new(free.x, free.y + along, thickness, length)
            } else {
                Rect::new(free.x + along, free.y, length, thickness)
            });
            along += length;
        }
        if wide {
            free.x += thickness;
            free.w -= thickness;
        } else {
            free.y += thickness;
            free.h -= thickness;
        }
        start = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_are_proportional_and_inside() {
        let area = Rect::new(10.0, 10.0, 600.0, 400.0);
        let weights = [60, 30, 20, 10, 5, 1];
        let rects = layout(&weights, area);
        let total: u64 = weights.iter().sum();
        for (r, w) in rects.iter().zip(weights) {
            let want = area.w * area.h * w as f32 / total as f32;
            assert!((r.w * r.h - want).abs() < 1.0);
            assert!(r.x >= 9.9 && r.y >= 9.9 && r.x + r.w <= 610.1 && r.y + r.h <= 410.1);
        }
        assert_eq!(layout(&[0, 0], area).len(), 2);
    }
}
