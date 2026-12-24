# Aethryon design system: "Aurora"

Ink-indigo layered surfaces, a mint accent with violet secondary, hairline borders and soft 9 to 14 px
corners. The layout conventions (sidebar, custom title bar, column tables, launcher grid) were studied
from winrust-re; code, icons and palette are Aethryon's own.

- Own title bar on every window; the bar is a floating dock with rounded corners (Windows 11).
- Icons: original polyline set in `aethryon-ui/src/icons.rs`, tinted by meaning.
- Type: Segoe UI Variable where present, else Segoe UI; 13.5 body, 12 secondary, 20 headings.
- Text contrast at least 4.5:1, input outlines and focus at least 3:1 (tested). High contrast uses the
  user's Windows colours and drops decorative tints.
- No animation or transparency, to stay light on old hardware.

`scripts/preview.py` draws a screen's draw list to PNG for review. It approximates the Windows renderer.
