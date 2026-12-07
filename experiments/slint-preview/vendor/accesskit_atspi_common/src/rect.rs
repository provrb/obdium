// Copyright 2022 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use serde::{Deserialize, Serialize};
use zbus::{OwnedVariant, Type, Variant};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, OwnedVariant, Type, Variant,
)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const INVALID: Rect = Rect {
        x: -1,
        y: -1,
        width: -1,
        height: -1,
    };
}

impl From<accesskit::Rect> for Rect {
    fn from(value: accesskit::Rect) -> Rect {
        Rect {
            x: value.x0 as i32,
            y: value.y0 as i32,
            width: value.width() as i32,
            height: value.height() as i32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::wire::{serialized::Context, to_bytes, LE};

    #[test]
    fn rectangle_preserves_wire_layout() {
        let rect = Rect { x: -1, y: 2, width: 30, height: 40 };
        assert_eq!(Rect::SIGNATURE.to_string(), "(iiii)");
        let data = to_bytes(Context::new(LE, 0), &rect).unwrap();
        assert_eq!(data.bytes(), &[255, 255, 255, 255, 2, 0, 0, 0, 30, 0, 0, 0, 40, 0, 0, 0]);
        let (decoded, _) = data.deserialize::<Rect>().unwrap();
        assert_eq!(decoded, rect);
    }
}
