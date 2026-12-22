# Settings and shortcut inventory (generated from source; may be incomplete)

## Primary: global hotkey registrations

- `plugins/rs-shell/src/main.rs:275` `RegisterHotKey(h, id, s.mods | MOD_NOREPEAT, s.vk) }; } } }`
- `plugins/rtaskmgr-win32/src/main.rs:74` `RegisterHotKey(hwnd, 1, s.mods | 0x4000 /* MOD_NOREPEAT */, s.vk) }; } } `
- `plugins/rust-search/src/bin/rs-launcher.rs:808` `RegisterHotKey(h, id, s.mods | MOD_NOREPEAT, s.vk) == 0 && id == 1 { ok = false; } }`
- `plugins/rust-search/src/bin/rs-launcher.rs:856` `RegisterHotKey(h, MOD_KEY0 + keys.len() as i32, mods | MOD_NOREPEAT, *vk) != 0 { keys.push(cmd.clone`

## Primary: settings structures

- plugins/rtaskmgr-win32 `Settings`: view, sort, desc, pos, size, to_tray, tray_asked, theme, etw, gpu_temp_always, cpu_graph, kernel_times, summary, speed, colw, rules
- plugins/rust-explorer `ShareConfig`: targets
- vendor `Options`: title, size, min_size, vsync, low_power, visible, icon, title_bar_follows_theme, title_bar_colors

## Fork: global hotkey registrations

- `plugins/rs-shell/src/main.rs:328` `RegisterHotKey(ptr::null_mut(), 1, MOD_WIN | MOD_NOREPEAT, 'D' as u32); RegisterHotKey(ptr::null_mut`
- `plugins/rs-shell/src/main.rs:329` `RegisterHotKey(ptr::null_mut(), 2, MOD_WIN | MOD_NOREPEAT, 'E' as u32); let mut m: MSG = std::mem::z`
- `plugins/rust-search/src/bin/rs-launcher.rs:1098` `RegisterHotKey(main, 1, hk_mods | MOD_NOREPEAT, hk_vk) == 0 { MessageBoxW(null_mut(), wide(winrust_c`

## Fork: settings structures

- plugins/rs-notepad `Settings`: wrap, numbers, zoom, family, size, weight, italic
- plugins/rs-regedit `Settings`: key, open, favs, find
- plugins/rtaskmgr-win32 `Settings`: view, sort, desc, pos, size, to_tray, tray_asked, theme, etw, summary, gpu_temp_always, colw, rules, run
- plugins/rust-explorer `Config`: size, parent, instance, flags, common_buttons, title, main_icon, heading, content, button_count, buttons, default_button, radio_count, radios, default_radio, verification, expanded, expanded_control, collapsed_control, footer_icon, footer, callback, callback_data, width
- plugins/rust-settings `Settings`: page, pg, hist, q, aq, found, index, scroll, flash, reveal, open, armed, armed_until, fields, field_err, field_err_key, hidden_asked, connecting, pair, pair_note, pair_seq, pair_seen, cleaning, syncing, metering, confirm, arr, mons, sel_mon, wu_badge, demo_identify, arr_box, hold, anchors, first_select, tracks, flat, flat_base, pick, hwnd, ticks, sig, next_refresh, follow, give_up, tick_at, demo_clicks, terms, rd, wu_chip, wall_pics, win, menu_dirty, menu_new
- plugins/rust-term `Settings`: theme, px, shell, ghost, did_you_mean, blink, hints, dim, find_case, here, exit_closes, confirm_close
- plugins/topbar `Prefs`: h12, words, sun_first, snd, vol, fade, snz, bar, dnd_ring
- plugins/topbar `RecOptions`: area, mic, out, fps
- plugins/videoview `Settings`: volume, mute, sub_size, ambient, aspect, autoplay, remaining, side
- plugins/videoview `Config`: hwnd, msg, adapter_luid
- ui `Options`: class, size, icon, place_file

