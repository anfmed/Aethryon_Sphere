use std::cell::RefCell;
use std::path::{Path, PathBuf};

use aethryon_ui::theme::Color;
use aethryon_ui::{Align, Cmd, Rect};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F, D2D1_GRADIENT_STOP};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::{HSTRING, PCWSTR, Result, w};
use windows_numerics::Vector2;

pub(crate) struct Renderer {
    pub d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
    family: PCWSTR,
    /// Last decoded image; belongs to one render target.
    image: RefCell<Option<(PathBuf, ID2D1Bitmap)>>,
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
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            // Windows 11 has the variable Segoe; older systems use the classic one.
            let mut fonts = None;
            dwrite.GetSystemFontCollection(&mut fonts, false)?;
            let (mut index, mut found) = (0, Default::default());
            if let Some(fonts) = fonts {
                fonts.FindFamilyName(w!("Segoe UI Variable Text"), &mut index, &mut found)?;
            }
            let family = if found.as_bool() {
                w!("Segoe UI Variable Text")
            } else {
                w!("Segoe UI")
            };
            Ok(Self {
                d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
                dwrite,
                family,
                image: RefCell::new(None),
            })
        }
    }

    /// Call when the render target is recreated.
    pub fn forget_images(&self) {
        self.image.borrow_mut().take();
    }

    fn bitmap(&self, target: &ID2D1RenderTarget, path: &Path) -> Result<ID2D1Bitmap> {
        if let Some((cached, bitmap)) = &*self.image.borrow()
            && cached == path
        {
            return Ok(bitmap.clone());
        }
        // SAFETY: COM calls on live objects; the path string outlives the call.
        let bitmap = unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let decoder = wic.CreateDecoderFromFilename(
                &HSTRING::from(path),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?;
            let frame = decoder.GetFrame(0)?;
            let converter = wic.CreateFormatConverter()?;
            converter.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )?;
            target.CreateBitmapFromWicBitmap(&converter, None)?
        };
        *self.image.borrow_mut() = Some((path.into(), bitmap.clone()));
        Ok(bitmap)
    }

    fn layout(
        &self,
        text: &str,
        r: Rect,
        size: f32,
        bold: bool,
        align: Align,
    ) -> Result<IDWriteTextLayout> {
        self.styled(text, r, size, bold, align, false)
    }

    fn styled(
        &self,
        text: &str,
        r: Rect,
        size: f32,
        bold: bool,
        align: Align,
        mono: bool,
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
                if mono { w!("Consolas") } else { self.family },
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("en-us"),
            )?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            match align {
                Align::Left => {}
                Align::Center => format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?,
                Align::Right => format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            }
            self.dwrite
                .CreateTextLayout(&wide, &format, r.w.max(0.0), r.h.max(0.0))
        }
    }

    /// Byte offset in `text` nearest to `x`, measured from the field's left edge.
    pub fn hit_text(&self, text: &str, r: Rect, size: f32, x: f32, mono: bool) -> Result<usize> {
        let layout = self.styled(text, r, size, false, Align::Left, mono)?;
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
            target.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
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
                Cmd::Glass {
                    rect: r,
                    radius,
                    color,
                    alpha,
                } => {
                    let soft = brush(*color)?;
                    soft.SetOpacity(*alpha);
                    target.FillRoundedRectangle(&rounded(*r, *radius), &soft);
                }
                Cmd::Gradient {
                    rect: r,
                    radius,
                    from,
                    to,
                } => {
                    if r.w > 0.0 {
                        let stops = [
                            D2D1_GRADIENT_STOP {
                                position: 0.0,
                                color: color(*from),
                            },
                            D2D1_GRADIENT_STOP {
                                position: 1.0,
                                color: color(*to),
                            },
                        ];
                        let collection = target.CreateGradientStopCollection(
                            &stops,
                            D2D1_GAMMA_2_2,
                            D2D1_EXTEND_MODE_CLAMP,
                        )?;
                        let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                            startPoint: Vector2 { X: r.x, Y: r.y },
                            endPoint: Vector2 {
                                X: r.x + r.w,
                                Y: r.y,
                            },
                        };
                        let gradient =
                            target.CreateLinearGradientBrush(&line, None, &collection)?;
                        target.FillRoundedRectangle(&rounded(*r, *radius), &gradient);
                    }
                }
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
                    align,
                } => {
                    let layout = self.layout(text, *r, *size, *bold, *align)?;
                    let origin = Vector2 { X: r.x, Y: r.y };
                    target.DrawTextLayout(
                        origin,
                        &layout,
                        &brush(*color)?,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                    );
                }
                Cmd::Image { rect: r, path } => {
                    // An unreadable image leaves the area empty rather than failing the frame.
                    if let Ok(bitmap) = self.bitmap(target, path) {
                        let size = bitmap.GetSize();
                        let k = (r.w / size.width).min(r.h / size.height).min(1.0);
                        let fit = Rect::new(r.x, r.y, size.width * k, size.height * k);
                        let linear = D2D1_BITMAP_INTERPOLATION_MODE_LINEAR;
                        target.DrawBitmap(&bitmap, Some(&rect(fit)), 1.0, linear, None);
                    }
                }
                Cmd::Field {
                    rect: r,
                    text,
                    color,
                    selection,
                    on_selection,
                    caret,
                    marked,
                    mono,
                } => {
                    let size = aethryon_ui::theme::BODY;
                    let layout = self.styled(text, *r, size, false, Align::Left, *mono)?;
                    let origin = Vector2 { X: r.x, Y: r.y };
                    let ink = brush(*color)?;
                    target.PushAxisAlignedClip(&rect(*r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                    target.DrawTextLayout(origin, &layout, &ink, D2D1_DRAW_TEXT_OPTIONS_NONE);
                    let result = (|| {
                        let top = if *mono { 2.0 } else { 6.0 };
                        let (from, to) = *marked;
                        if from < to {
                            let a = r.x + Self::caret_x(&layout, to_utf16_len(text, from))?;
                            let b = r.x + Self::caret_x(&layout, to_utf16_len(text, to))?;
                            let sel =
                                Rect::new(a.min(b), r.y + top, (b - a).abs(), r.h - 2.0 * top);
                            target.FillRectangle(&rect(sel), &brush(*selection)?);
                            target.PushAxisAlignedClip(&rect(sel), D2D1_ANTIALIAS_MODE_ALIASED);
                            let over = brush(*on_selection)?;
                            target.DrawTextLayout(
                                origin,
                                &layout,
                                &over,
                                D2D1_DRAW_TEXT_OPTIONS_NONE,
                            );
                            target.PopAxisAlignedClip();
                        }
                        if let Some(caret) = caret {
                            let x = r.x + Self::caret_x(&layout, to_utf16_len(text, *caret))?;
                            let bar = Rect::new(x, r.y + top + 1.0, 1.0, r.h - 2.0 * top - 2.0);
                            target.FillRectangle(&rect(bar), &ink);
                        }
                        Ok(())
                    })();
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
