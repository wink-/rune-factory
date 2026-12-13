use rune::Color;
use rune_kit_core::Kit;

pub struct Theme {
    pub kit: Kit,
    pub canvas: Color,
    pub panel: Color,
    pub line: Color,
    pub ink: Color,
    pub muted: Color,
    pub good: Color,
    pub warning: Color,
    pub danger: Color,
}

impl Theme {
    pub fn new(light: bool) -> Self {
        let tone = |dark, bright| Color::srgb(if light { bright } else { dark });
        let mut kit = Kit::neutral(!light);
        kit.c.layer_04 = tone(0x596576, 0x8795aa);
        kit.c.bg_accent = tone(0x18866e, 0x08745c);
        kit.c.text_faint = tone(0xb8c3d6, 0x45536a);
        Self {
            kit,
            canvas: tone(0x11151c, 0xf2f4f8),
            panel: tone(0x191f29, 0xffffff),
            line: tone(0x2b3340, 0xdce2eb),
            ink: tone(0xf3f6fb, 0x172334),
            muted: tone(0xa3aec0, 0x526178),
            good: tone(0x64ddbb, 0x08745c),
            warning: tone(0xffc372, 0x955400),
            danger: tone(0xff8a94, 0xb52844),
        }
    }
}
