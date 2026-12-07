use super::Stroke;

pub const COMMAND: &str = "⌘";
const OPTION: &str = "⌥";
const CONTROL: &str = "⌃";
const SHIFT: &str = "⇧";
const FUNCTION: &str = "Fn / Globe";
const CAPS_LOCK: &str = "Caps Lock";
const MEDIA_BASE: u32 = 0x10000;

// Quartz's device flags distinguish the two sides even when both keys are held.
pub const MODIFIERS: [(u64, &str); 5] = [
    (1 << 18, CONTROL),
    (1 << 19, OPTION),
    (1 << 17, SHIFT),
    (1 << 20, COMMAND),
    (1 << 23, FUNCTION),
];

fn modifier(key: u16) -> Option<(usize, u64)> {
    Some(match key {
        0x36 => (3, 0x10), // Right Command
        0x37 => (3, 0x08),
        0x38 => (2, 0x02),
        0x3c => (2, 0x04),
        0x3a => (1, 0x20),
        0x3d => (1, 0x40),
        0x3b => (0, 0x01),
        0x3e => (0, 0x2000),
        0x3f => (4, 0),
        _ => return None,
    })
}

#[derive(Default)]
pub struct Keys {
    down: [bool; 10],
    pending: Option<(u16, Vec<String>)>,
}

impl Keys {
    fn caps(&self, flags: u64) -> impl Iterator<Item = String> + '_ {
        MODIFIERS
            .into_iter()
            .enumerate()
            .filter(move |&(index, (mask, _))| {
                if index == 4 {
                    self.down[9]
                } else {
                    flags & mask != 0
                }
            })
            .map(|(_, (_, label))| label.into())
    }

    pub fn modifier(&mut self, key: u16, flags: u64, gamer: bool) -> Vec<Stroke> {
        // Caps Lock reports its toggle state, with no separate physical release.
        if key == 0x39 {
            self.pending = None;
            return if gamer {
                tap(key.into(), CAPS_LOCK)
            } else {
                vec![Stroke::Key {
                    shortcut: false,
                    caps: vec![CAPS_LOCK.into()],
                }]
            };
        }

        let Some((group, side)) = modifier(key) else {
            return Vec::new();
        };
        let index = (key - 0x36) as usize;
        let (mask, label) = MODIFIERS[group];
        let sides = match group {
            0 => 0x2001,
            1 => 0x60,
            2 => 0x06,
            3 => 0x18,
            _ => 0,
        };
        let pressed = flags & mask != 0
            && (side == 0 || flags & side != 0 || flags & sides == 0 && !self.down[index]);
        if std::mem::replace(&mut self.down[index], pressed) == pressed {
            return Vec::new();
        }
        if gamer {
            self.pending = None;
            return vec![game_key(key.into(), label, pressed)];
        }
        if pressed {
            self.pending = Some((key, self.caps(flags).collect()));
        } else if self.pending.as_ref().is_some_and(|(code, _)| *code == key) {
            let (_, caps) = self.pending.take().unwrap();
            return vec![Stroke::Key {
                shortcut: caps.len() > 1,
                caps,
            }];
        }
        Vec::new()
    }

    pub fn uses_shortcut_label(&self, flags: u64) -> bool {
        self.down[9]
            || [0, 1, 3]
                .into_iter()
                .any(|index| flags & MODIFIERS[index].0 != 0)
    }

    pub fn keyboard(
        &mut self,
        key: u16,
        flags: u64,
        pressed: bool,
        repeat: bool,
        gamer: bool,
        translated: &str,
    ) -> Vec<Stroke> {
        if gamer && (!pressed || repeat) {
            return if pressed {
                Vec::new()
            } else {
                vec![Stroke::GameRelease { code: key.into() }]
            };
        }
        if !pressed {
            return Vec::new();
        }
        self.pending = None;
        let special = special_key(key);
        let shortcut = self.uses_shortcut_label(flags);
        if !gamer && !shortcut {
            match key {
                0x31 => return vec![Stroke::Space],
                0x33 => return vec![Stroke::Backspace],
                _ if special.is_none() && printable(translated) => {
                    return translated.chars().map(Stroke::Text).collect();
                }
                _ => {}
            }
        }

        let label = special.map(str::to_owned).unwrap_or_else(|| {
            if printable(translated) {
                translated.to_uppercase()
            } else {
                format!("Key {key}")
            }
        });
        if gamer {
            return vec![game_key(key.into(), &label, true)];
        }
        let mut caps: Vec<_> = self.caps(flags).collect();
        let shortcut = !caps.is_empty();
        caps.push(label);
        vec![Stroke::Key { caps, shortcut }]
    }

    pub fn media(&mut self, data: u32, flags: u64, gamer: bool) -> Vec<Stroke> {
        let key = data >> 16;
        let label = match key {
            0 => "Volume +",
            1 => "Volume −",
            2 => "Brightness +",
            3 => "Brightness −",
            4 => "Caps Lock",
            5 => "Help",
            6 => "Power",
            7 => "Mute",
            8 => "↑",
            9 => "↓",
            10 => "Num Lock",
            11 => "Contrast +",
            12 => "Contrast −",
            13 => "Launch App",
            14 => "Eject",
            15 => "Video Mirror",
            16 => "Play/Pause",
            17 | 19 => "Next Track",
            18 | 20 => "Previous Track",
            21 => "Keyboard Backlight +",
            22 => "Keyboard Backlight −",
            23 => "Keyboard Backlight",
            _ => "Media key",
        };
        let pressed = match (data >> 8) & 0xff {
            0x0a => true,
            0x0b => false,
            _ => return Vec::new(),
        };
        if gamer {
            return if pressed && data & 1 != 0 {
                Vec::new()
            } else {
                vec![game_key(MEDIA_BASE + key, label, pressed)]
            };
        }
        if !pressed {
            return Vec::new();
        }
        self.pending = None;
        let mut caps: Vec<_> = self.caps(flags).collect();
        let shortcut = !caps.is_empty();
        caps.push(label.into());
        vec![Stroke::Key { caps, shortcut }]
    }
}

fn printable(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&c))
}

fn tap(code: u32, label: &str) -> Vec<Stroke> {
    vec![game_key(code, label, true), game_key(code, label, false)]
}

fn game_key(code: u32, label: &str, pressed: bool) -> Stroke {
    if pressed {
        Stroke::GamePress {
            code,
            label: label.into(),
        }
    } else {
        Stroke::GameRelease { code }
    }
}

pub fn special_key(key: u16) -> Option<&'static str> {
    Some(match key {
        0x24 => "Return",
        0x30 => "Tab",
        0x31 => "Space",
        0x33 => "Delete ⌫",
        0x34 => "Enter",
        0x35 => "Esc",
        0x39 => CAPS_LOCK,
        0x40 => "F17",
        0x41 => "Keypad Decimal",
        0x43 => "Keypad ×",
        0x45 => "Keypad +",
        0x47 => "Clear",
        0x48 => "Volume +",
        0x49 => "Volume −",
        0x4a => "Mute",
        0x4b => "Keypad ÷",
        0x4c => "Keypad Enter",
        0x4e => "Keypad −",
        0x4f => "F18",
        0x50 => "F19",
        0x51 => "Keypad =",
        0x52 => "Keypad 0",
        0x53 => "Keypad 1",
        0x54 => "Keypad 2",
        0x55 => "Keypad 3",
        0x56 => "Keypad 4",
        0x57 => "Keypad 5",
        0x58 => "Keypad 6",
        0x59 => "Keypad 7",
        0x5a => "F20",
        0x5b => "Keypad 8",
        0x5c => "Keypad 9",
        0x5f => "Keypad ,",
        0x60 => "F5",
        0x61 => "F6",
        0x62 => "F7",
        0x63 => "F3",
        0x64 => "F8",
        0x65 => "F9",
        0x66 => "英数",
        0x67 => "F11",
        0x68 => "かな",
        0x69 => "F13",
        0x6a => "F16",
        0x6b => "F14",
        0x6d => "F10",
        0x6e => "Menu",
        0x6f => "F12",
        0x71 => "F15",
        0x72 => "Help",
        0x73 => "Home",
        0x74 => "Page Up",
        0x75 => "Forward Delete ⌦",
        0x76 => "F4",
        0x77 => "End",
        0x78 => "F2",
        0x79 => "Page Down",
        0x7a => "F1",
        0x7b => "←",
        0x7c => "→",
        0x7d => "↓",
        0x7e => "↑",
        0x7f => "Power",
        0x81 => "Spotlight",
        0xa0 => "Mission Control",
        0xb0 => "Dictation",
        0xb2 => "Do Not Disturb",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_shift_chord_consumes_pending_modifiers() {
        let mut keys = Keys::default();
        let cmd = MODIFIERS[3].0 | 0x08;
        let shift = MODIFIERS[2].0 | 0x02;
        assert!(keys.modifier(0x37, cmd, false).is_empty());
        assert!(keys.modifier(0x38, cmd | shift, false).is_empty());
        assert_eq!(
            keys.keyboard(0x01, cmd | shift, true, false, false, "s"),
            vec![Stroke::Key {
                caps: vec!["⇧".into(), "⌘".into(), "S".into()],
                shortcut: true
            }]
        );
        assert!(keys.modifier(0x38, cmd, false).is_empty());
        assert!(keys.modifier(0x37, 0, false).is_empty());
    }

    #[test]
    fn gamer_mode_distinguishes_both_command_keys() {
        let mut keys = Keys::default();
        let cmd = MODIFIERS[3].0;
        assert_eq!(
            keys.modifier(0x37, cmd | 0x08, true),
            vec![game_key(0x37, COMMAND, true)]
        );
        assert_eq!(
            keys.modifier(0x36, cmd | 0x18, true),
            vec![game_key(0x36, COMMAND, true)]
        );
        assert_eq!(
            keys.modifier(0x37, cmd | 0x10, true),
            vec![game_key(0x37, COMMAND, false)]
        );
        assert_eq!(
            keys.modifier(0x36, 0, true),
            vec![game_key(0x36, COMMAND, false)]
        );
    }

    #[test]
    fn globe_and_media_have_native_labels_and_release_events() {
        let mut keys = Keys::default();
        assert!(keys.modifier(0x3f, MODIFIERS[4].0, false).is_empty());
        assert_eq!(
            keys.modifier(0x3f, 0, false),
            vec![Stroke::Key {
                caps: vec![FUNCTION.into()],
                shortcut: false
            }]
        );
        assert_eq!(
            keys.media(16 << 16 | 0x0a00, 0, true),
            vec![game_key(MEDIA_BASE + 16, "Play/Pause", true)]
        );
        assert!(keys.media(16 << 16 | 0x0a01, 0, true).is_empty());
        assert_eq!(
            keys.media(16 << 16 | 0x0b00, 0, true),
            vec![game_key(MEDIA_BASE + 16, "Play/Pause", false)]
        );
        assert_eq!(special_key(0x75), Some("Forward Delete ⌦"));
        assert_eq!(special_key(0x5a), Some("F20"));
        assert_eq!(special_key(0x81), Some("Spotlight"));
        assert_eq!(special_key(0xa0), Some("Mission Control"));
        assert_eq!(special_key(0xb0), Some("Dictation"));
        assert_eq!(special_key(0xb2), Some("Do Not Disturb"));
    }
}
