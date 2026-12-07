/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::ops::Range;

use app_units::Au;
use euclid::default::Point2D as UntypedPoint2D;
use euclid::{Box2D, Point2D, Vector2D};
use icu_properties::props::{EnumeratedProperty, VerticalOrientation};
use malloc_size_of_derive::MallocSizeOf;
use style::Zero;
use style::logical_geometry::WritingMode;
use style::properties::ComputedValues;
use style_traits::CSSPixel;
use webrender_api::FontInstanceFlags;

use crate::geom::{PhysicalPoint, PhysicalRect};

/// The physical orientation of the painted glyphs in a particular run of text.
#[derive(Clone, Copy, Debug, Eq, Hash, MallocSizeOf, PartialEq)]
pub enum TextRunOrientation {
    /// The glyphs are painted horizontally.
    Horizontal,
    /// The glyphs are painted vertically, but upright i.e. the same physical orientation
    /// as [`Self::Horizontal`], but in a vertical writing mode.
    VerticalUpright,
    /// The glyphs are painted vertically, but rotated 90 degrees clockwise from their
    /// upright orientation.
    VerticalSidewaysRight,
    /// The glyphs are painted vertically, but rotated 90 degrees counter-clockwise from their
    /// upright orientation.
    VerticalSidewaysLeft,
}

impl TextRunOrientation {
    pub(crate) fn from_character_and_style(character: char, parent_style: &ComputedValues) -> Self {
        let writing_mode = parent_style.writing_mode;
        if !writing_mode.is_vertical() {
            Self::Horizontal
        } else if writing_mode.is_upright() {
            Self::VerticalUpright
        } else if writing_mode.is_sideways() {
            if writing_mode.contains(WritingMode::VERTICAL_LR | WritingMode::VERTICAL_SIDEWAYS) {
                Self::VerticalSidewaysLeft
            } else {
                Self::VerticalSidewaysRight
            }
        } else {
            // This case is `text-orientation: mixed`.
            match VerticalOrientation::for_char(character) {
                VerticalOrientation::Rotated | VerticalOrientation::TransformedRotated => {
                    Self::VerticalSidewaysRight
                },
                _ => Self::VerticalUpright,
            }
        }
    }

    /// Convert a glyph offset in a shaped text run into a physical offset. If the glyph is
    /// rotated, the physical offset must be rotated as well.
    pub(crate) fn glyph_offset_to_physical(
        self,
        glyph_offset: UntypedPoint2D<Au>,
    ) -> Vector2D<Au, CSSPixel> {
        match self {
            TextRunOrientation::Horizontal | TextRunOrientation::VerticalUpright => glyph_offset,
            TextRunOrientation::VerticalSidewaysRight => {
                Point2D::new(glyph_offset.y, glyph_offset.x)
            },
            TextRunOrientation::VerticalSidewaysLeft => {
                Point2D::new(-glyph_offset.y, glyph_offset.x)
            },
        }
        .to_vector()
        .cast_unit()
    }

    /// Convert a distance along the inline axis in a shaped text run into a physical offset. If the
    /// glyph is rotated, the physical advance must be rotated as well.
    pub(crate) fn inline_advance_to_physical(self, advance: Au) -> Vector2D<Au, CSSPixel> {
        match self {
            TextRunOrientation::Horizontal => Vector2D::new(advance, Au::zero()),
            TextRunOrientation::VerticalUpright | TextRunOrientation::VerticalSidewaysRight => {
                Vector2D::new(Au::zero(), advance)
            },
            TextRunOrientation::VerticalSidewaysLeft => Vector2D::new(Au::zero(), -advance),
        }
    }

    pub(crate) fn block_offset_to_physical(self, offset: Au) -> Vector2D<Au, CSSPixel> {
        match self {
            TextRunOrientation::Horizontal => Vector2D::new(Au::zero(), offset),
            TextRunOrientation::VerticalUpright | TextRunOrientation::VerticalSidewaysRight => {
                Vector2D::new(-offset, Au::zero())
            },
            TextRunOrientation::VerticalSidewaysLeft => Vector2D::new(offset, Au::zero()),
        }
    }

    /// Given a rectangle that text with this orientation is supposed to be rendered in, find the
    /// line over origin of glyph painting.
    pub(crate) fn inline_start_corner(self, rect: &PhysicalRect<Au>) -> PhysicalPoint<Au> {
        match self {
            Self::VerticalSidewaysLeft => Point2D::new(rect.min_x(), rect.max_y()),
            TextRunOrientation::VerticalUpright | TextRunOrientation::VerticalSidewaysRight => {
                Point2D::new(rect.max_x(), rect.min_y())
            },
            _ => rect.origin,
        }
    }

    pub(crate) fn block_range_in_rect(
        self,
        rect: &PhysicalRect<Au>,
        block_range: Range<Au>,
    ) -> Box2D<Au, CSSPixel> {
        let inline_start_corner = self.inline_start_corner(rect);
        let start_point = inline_start_corner + self.block_offset_to_physical(block_range.start);
        let mut end_point = inline_start_corner + self.block_offset_to_physical(block_range.end);
        match self {
            TextRunOrientation::Horizontal => end_point.x = rect.max_x(),
            TextRunOrientation::VerticalUpright | TextRunOrientation::VerticalSidewaysRight => {
                end_point.y = rect.max_y()
            },
            TextRunOrientation::VerticalSidewaysLeft => end_point.y = rect.min_y(),
        };
        Box2D::from_points([start_point, end_point])
    }

    /// Get the extra [`FontInstanceFlags`] that this orientation needs for fonts that it sends to
    /// WebRender.
    pub(crate) fn webrender_font_instance_flags(self) -> FontInstanceFlags {
        match self {
            Self::Horizontal | Self::VerticalUpright => FontInstanceFlags::empty(),
            Self::VerticalSidewaysRight => FontInstanceFlags::TRANSPOSE | FontInstanceFlags::FLIP_X,
            Self::VerticalSidewaysLeft => FontInstanceFlags::TRANSPOSE | FontInstanceFlags::FLIP_Y,
        }
    }
}
