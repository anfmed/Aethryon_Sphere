use std::path::Path;

use aethryon_ui::theme::Color;
use aethryon_ui::{Cmd, Rect};
use windows::Win32::Foundation::GENERIC_WRITE;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::{HSTRING, Result, w};
use windows_numerics::Vector2;

pub(crate) struct Renderer {
    pub d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
}

fn rect(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.x + r.w,
        bottom: r.y + r.h,
    }
}

fn color(c: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: f32::from(c.0) / 255.0,
        g: f32::from(c.1) / 255.0,
        b: f32::from(c.2) / 255.0,
        a: 1.0,
    }
}

fn to_utf16_len(text: &str, byte: usize) -> u32 {
    text.get(..byte)
        .map_or(0, |s| s.encode_utf16().count() as u32)
}

impl Renderer {
    pub fn new() -> Result<Self> {
        // SAFETY: factory creation takes no borrowed pointers.
        unsafe {
            Ok(Self {
                d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
                dwrite: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
            })
        }
    }

    fn layout(
        &self,
        text: &str,
        r: Rect,
        size: f32,
        bold: bool,
        centered: bool,
    ) -> Result<IDWriteTextLayout> {
        let weight = if bold {
            DWRITE_FONT_WEIGHT_SEMI_BOLD
        } else {
            DWRITE_FONT_WEIGHT_NORMAL
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: all strings and slices outlive the calls.
        unsafe {
            let format = self.dwrite.CreateTextFormat(
                w!("Segoe UI"),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("en-us"),
            )?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            if centered {
                format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            }
            self.dwrite
                .CreateTextLayout(&wide, &format, r.w.max(0.0), r.h.max(0.0))
        }
    }

    /// Byte offset in `text` nearest to `x`, measured from the field's left edge.
    pub fn hit_text(&self, text: &str, r: Rect, size: f32, x: f32) -> Result<usize> {
        let layout = self.layout(text, r, size, false, false)?;
        let mut trailing = Default::default();
        let mut inside = Default::default();
        let mut m = DWRITE_HIT_TEST_METRICS::default();
        // SAFETY: the out parameters are live locals.
        unsafe { layout.HitTestPoint(x, r.h / 2.0, &mut trailing, &mut inside, &mut m)? };
        let target = m.textPosition + if trailing.as_bool() { m.length } else { 0 };
        let mut units = 0;
        for (byte, c) in text.char_indices() {
            if units >= target {
                return Ok(byte);
            }
            units += c.len_utf16() as u32;
        }
        Ok(text.len())
    }

    fn caret_x(layout: &IDWriteTextLayout, position: u32) -> Result<f32> {
        let (mut x, mut y) = (0.0, 0.0);
        let mut m = DWRITE_HIT_TEST_METRICS::default();
        // SAFETY: the out parameters are live locals.
        unsafe { layout.HitTestTextPosition(position, false, &mut x, &mut y, &mut m)? };
        Ok(x)
    }

    pub fn draw(&self, target: &ID2D1RenderTarget, cmds: &[Cmd]) -> Result<()> {
        // SAFETY: BeginDraw/EndDraw bracket all drawing on this thread's target.
        unsafe {
            target.BeginDraw();
            let drawn = cmds.iter().try_for_each(|c| self.command(target, c));
            target.EndDraw(None, None)?;
            drawn
        }
    }

    fn command(&self, target: &ID2D1RenderTarget, cmd: &Cmd) -> Result<()> {
        // SAFETY: called between BeginDraw and EndDraw with live resources.
        unsafe {
            let brush = |c: Color| target.CreateSolidColorBrush(&color(c), None);
            let rounded = |r: Rect, radius: f32| D2D1_ROUNDED_RECT {
                rect: rect(r),
                radiusX: radius,
                radiusY: radius,
            };
            match cmd {
                Cmd::Fill {
                    rect: r,
                    radius,
                    color,
                } => {
                    target.FillRoundedRectangle(&rounded(*r, *radius), &brush(*color)?);
                }
                Cmd::Stroke {
                    rect: r,
                    radius,
                    color,
                    width,
                } => {
                    target.DrawRoundedRectangle(
                        &rounded(*r, *radius),
                        &brush(*color)?,
                        *width,
                        None,
                    );
                }
                Cmd::Line {
                    from,
                    to,
                    color,
                    width,
                } => {
                    let (a, b) = (
                        Vector2 {
                            X: from.0,
                            Y: from.1,
                        },
                        Vector2 { X: to.0, Y: to.1 },
                    );
                    target.DrawLine(a, b, &brush(*color)?, *width, None);
                }
                Cmd::Text {
                    rect: r,
                    text,
                    color,
                    size,
                    bold,
                    centered,
                } => {
                    let layout = self.layout(text, *r, *size, *bold, *centered)?;
                    let origin = Vector2 { X: r.x, Y: r.y };
                    target.DrawTextLayout(
                        origin,
                        &layout,
                        &brush(*color)?,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    );
                }
                Cmd::Field {
                    rect: r,
                    text,
                    color,
                    selection,
                    on_selection,
                    caret,
                    anchor,
                } => {
                    let layout = self.layout(text, *r, aethryon_ui::theme::BODY, false, false)?;
                    let origin = Vector2 { X: r.x, Y: r.y };
                    let ink = brush(*color)?;
                    target.PushAxisAlignedClip(&rect(*r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                    target.DrawTextLayout(origin, &layout, &ink, D2D1_DRAW_TEXT_OPTIONS_NONE);
                    let mut result = Ok(());
                    if let Some(caret) = caret {
                        result = (|| {
                            let cx = r.x + Self::caret_x(&layout, to_utf16_len(text, *caret))?;
                            let ax = r.x + Self::caret_x(&layout, to_utf16_len(text, *anchor))?;
                            if cx != ax {
                                let sel =
                                    Rect::new(cx.min(ax), r.y + 6.0, (cx - ax).abs(), r.h - 12.0);
                                target.FillRectangle(&rect(sel), &brush(*selection)?);
                                target.PushAxisAlignedClip(&rect(sel), D2D1_ANTIALIAS_MODE_ALIASED);
                                target.DrawTextLayout(
                                    origin,
                                    &layout,
                                    &brush(*on_selection)?,
                                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                                );
                                target.PopAxisAlignedClip();
                            }
                            target.FillRectangle(
                                &rect(Rect::new(cx, r.y + 7.0, 1.0, r.h - 14.0)),
                                &ink,
                            );
                            Ok(())
                        })();
                    }
                    target.PopAxisAlignedClip();
                    return result;
                }
            }
        }
        Ok(())
    }
}

/// Renders off screen to a PNG and returns the top-left pixel as RGB.
pub fn snapshot_png(cmds: &[Cmd], width: u32, height: u32, path: &Path) -> Result<(u8, u8, u8)> {
    let renderer = Renderer::new()?;
    // SAFETY: COM is initialised first; all pointers refer to live locals.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = wic.CreateBitmap(
            width,
            height,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapCacheOnDemand,
        )?;
        let target = renderer
            .d2d
            .CreateWicBitmapRenderTarget(&bitmap, &D2D1_RENDER_TARGET_PROPERTIES::default())?;
        renderer.draw(&target, cmds)?;

        let stream = wic.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
        let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(windows::core::Error::from_thread)?;
        frame.Initialize(None)?;
        frame.SetSize(width, height)?;
        let mut format = GUID_WICPixelFormat32bppPBGRA;
        frame.SetPixelFormat(&mut format)?;
        frame.WriteSource(&bitmap, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()?;

        let stride = width * 4;
        let mut pixels = vec![0u8; (stride * height) as usize];
        bitmap.CopyPixels(std::ptr::null(), stride, &mut pixels)?;
        Ok((pixels[2], pixels[1], pixels[0]))
    }
}
