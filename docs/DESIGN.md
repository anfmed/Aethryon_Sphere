# Aethryon design system

Identity: calm neutral surfaces, one teal accent, violet keyboard-focus ring. The mark is an original three-stroke "A" (`Icon::Logo`), a placeholder until the owner supplies a logo.

- Type: Segoe UI from Windows (nothing bundled); 14 body, 22 title. Other scripts use DirectWrite fallback.
- Metrics: spacing 8, radius 6 (cards 12), control height 32, all in device-independent pixels.
- Contrast: text at least 4.5:1, borders and focus at least 3:1 (tested). High contrast uses the user's Windows colours.
- Motion and transparency: none. Anything added later must respect reduced motion.
- Components: heading, label, button (normal, primary, danger), checkbox, switch, radio, slider, progress, text field, side tab, list item, menu, card, dialog, toast, line icons.

## Layout patterns for later milestones
- Application window: 184 px side navigation, content column capped at 520 px for forms.
- Settings: one card per topic; changes apply at once and are journaled.
- Dialog: centred, modal, Cancel left of the confirming button; Escape cancels.
- Context menu: opens at the pointer, stays inside the window, Escape or outside click closes.
- Notification: toast at bottom right. Tray flyout: card anchored to the bar, same menu items.

## Known limitations
Single-line text only; no scrolling; the context menu opens by mouse or button, not the Menu key; IME composition uses the Windows default window; not yet tried with Narrator.
