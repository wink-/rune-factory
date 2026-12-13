//! Theme, typography, density and accessible desktop chrome shared by the example apps.
use crate::{
    Bind,
    kit::{Button, ButtonVariant, Kit, root},
};
use rune::{Color, El, TextStyle, col, el, row, spacer, text};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Density {
    Compact,
    #[default]
    Comfortable,
}
impl Density {
    pub fn row(self) -> f32 {
        match self {
            Self::Compact => 34.,
            Self::Comfortable => 40.,
        }
    }
    pub fn gap(self) -> f32 {
        match self {
            Self::Compact => 8.,
            Self::Comfortable => 12.,
        }
    }
}
#[derive(Clone, Copy, Default)]
pub struct Appearance {
    pub dark: bool,
    pub density: Density,
}
impl Appearance {
    pub fn toggle_theme(&mut self) {
        self.dark = !self.dark;
    }
    pub fn toggle_density(&mut self) {
        self.density = match self.density {
            Density::Compact => Density::Comfortable,
            Density::Comfortable => Density::Compact,
        };
    }
}
#[derive(Clone, Copy)]
pub enum Accent {
    Ocean,
    Pine,
    Ochre,
    Iris,
    Rose,
}
#[derive(Clone, Copy)]
pub enum Tone {
    Main,
    Secondary,
    Accent,
    Good,
    Warning,
    Error,
}
#[derive(Clone, Copy)]
pub enum Type {
    Title,
    Metric,
    Heading,
    Body,
    Caption,
    Label,
}
impl Type {
    pub fn style(self) -> TextStyle {
        let (size, weight) = match self {
            Self::Title => (22., 680.),
            Self::Metric => (26., 650.),
            Self::Heading => (16., 640.),
            Self::Body => (14., 490.),
            Self::Caption => (12., 490.),
            Self::Label => (12., 640.),
        };
        TextStyle::new(size, weight)
    }
}
pub struct Design {
    pub kit: Kit,
    pub density: Density,
    pub narrow: bool,
    pub pad: f32,
    pub gap: f32,
    pub width: f32,
    pub height: f32,
}
impl Design {
    pub fn new(prefs: Appearance, accent: Accent, (width, height): (f32, f32)) -> Self {
        let dark = prefs.dark;
        let mut kit = Kit::neutral(dark);
        let c = &mut kit.c;
        let pair = |d, l| Color::srgb(if dark { d } else { l });
        let ink = match accent {
            Accent::Ocean => pair(0x87cfff, 0x125599),
            Accent::Pine => pair(0x68e0be, 0x00634f),
            Accent::Ochre => pair(0xffc671, 0x874409),
            Accent::Iris => pair(0xc6b3ff, 0x5b3cb4),
            Accent::Rose => pair(0xffa9c4, 0x9b315e),
        };
        c.page = pair(0x10151f, 0xf1f4f8);
        c.bg_base = pair(0x1a2230, 0xffffff);
        c.bg_deep = pair(0x121a26, 0xeef2f7);
        c.bg_button_neutral = pair(0x2a3647, 0xffffff);
        c.border_weak = pair(0x344254, 0xd7dfe9);
        c.border_base = pair(0x53647b, 0xc2ccda);
        c.border_focus = ink;
        c.layer_04 = pair(0x77869d, 0x718198);
        c.text_strong = pair(0xf5f8ff, 0x131d30);
        c.text_base = pair(0xe1e9f5, 0x25334a);
        c.text_muted = pair(0xbecade, 0x45556b);
        c.text_weak = pair(0xb4c3d8, 0x4c5c74);
        c.text_faint = pair(0xaebed3, 0x51627b);
        c.text_accent = ink;
        c.bg_accent = ink;
        c.bg_icon_button_contrast = ink;
        c.submit_highlight = Color::TRANSPARENT;
        c.submit_fg = pair(0x10151f, 0xffffff);
        c.submit_icon = c.submit_fg;
        c.success.fg = pair(0x7fe1ad, 0x076444);
        c.warning.fg = pair(0xffca72, 0x874300);
        c.danger.fg = pair(0xffa296, 0xad263d);
        let density = prefs.density;
        let narrow = width < 800.;
        let pad = if width < 600. {
            12.
        } else if density == Density::Compact {
            16.
        } else {
            24.
        };
        let gap = density.gap();
        Self {
            kit,
            density,
            narrow,
            pad,
            gap,
            width: (width - 2. * pad).max(1.),
            height: (height - 2. * pad - 52. - gap).max(1.),
        }
    }
    pub fn color(&self, t: Tone) -> Color {
        let c = &self.kit.c;
        match t {
            Tone::Main => c.text_strong,
            Tone::Secondary => c.text_weak,
            Tone::Accent => c.text_accent,
            Tone::Good => c.success.fg,
            Tone::Warning => c.warning.fg,
            Tone::Error => c.danger.fg,
        }
    }
    pub fn words(&self, value: impl Into<String>, role: Type, tone: Tone) -> El {
        text(value.into())
            .font(role.style())
            .color(self.color(tone))
            .truncate()
            .shrink()
            .min_w(0.)
    }
    pub fn heading(&self, s: impl Into<String>) -> El {
        self.words(s, Type::Heading, Tone::Main)
    }
    pub fn caption(&self, s: impl Into<String>) -> El {
        self.words(s, Type::Caption, Tone::Secondary)
    }
    pub fn label(&self, s: impl Into<String>) -> El {
        self.words(s, Type::Label, Tone::Accent)
    }
    pub fn card(&self) -> El {
        col()
            .gap(self.gap)
            .padding(self.gap + 4.)
            .radius(10.)
            .fill(self.kit.c.bg_base)
            .border(1., self.kit.c.border_weak)
            .min_h(0.)
            .min_w(0.)
    }
    pub fn stack(&self) -> El {
        col().gap(self.gap).grow(1.).min_w(0.).min_h(0.)
    }
    pub fn line(&self) -> El {
        row().gap(8.).center_y().min_w(0.)
    }
    pub fn status(&self, s: impl Into<String>, tone: Tone) -> El {
        self.line()
            .child(el().size(7., 7.).radius(4.).fill(self.color(tone)))
            .child(self.words(s, Type::Label, tone))
    }
    pub fn metric(&self, label: &str, value: impl Into<String>, tone: Tone) -> El {
        self.card()
            .grow(1.)
            .gap(5.)
            .child(self.caption(label))
            .child(self.words(
                value,
                if self.narrow {
                    Type::Heading
                } else {
                    Type::Metric
                },
                tone,
            ))
    }
    /// Keep the theme switch and density switch focusable even when the subtitle is omitted.
    pub fn frame<S: 'static>(
        &self,
        b: Bind<S, Appearance>,
        name: &str,
        detail: &str,
        content: El,
    ) -> El {
        self.frame_with(b, name, detail, content, None)
    }
    pub fn frame_with<S: 'static>(
        &self,
        b: Bind<S, Appearance>,
        name: &str,
        detail: &str,
        content: El,
        extra: Option<El>,
    ) -> El {
        let k = &self.kit;
        let mark = row()
            .gap(3.)
            .center_y()
            .child(el().size(5., 24.).radius(2.).fill(k.c.text_accent))
            .child(el().size(5., 14.).radius(2.).fill(k.c.text_accent));
        let mut title = col().gap(3.).shrink().min_w(0.).child(
            self.words(
                name,
                if self.narrow {
                    Type::Heading
                } else {
                    Type::Title
                },
                Tone::Main,
            )
            .key("app-name"),
        );
        if !self.narrow {
            title = title.child(self.caption(detail));
        }
        let dense = self.density == Density::Compact;
        let controls = self.line().h(52.).child(mark).child(title).child(spacer());
        let controls = if let Some(extra) = extra {
            controls.child(extra)
        } else {
            controls
        };
        let controls = controls
            .child(
                Button::new(if dense { "Roomy" } else { "Compact" })
                    .variant(ButtonVariant::Outline)
                    .help("Change layout density")
                    .on_press(move |s: &mut S| {
                        (b.edit)(s).toggle_density();
                    })
                    .build(k)
                    .key("density"),
            )
            .child(
                Button::new(if k.dark { "Light" } else { "Dark" })
                    .variant(ButtonVariant::Outline)
                    .on_press(move |s: &mut S| {
                        (b.edit)(s).toggle_theme();
                    })
                    .build(k)
                    .key("theme"),
            );
        root(
            col()
                .fill(k.c.page)
                .padding(self.pad)
                .gap(self.gap)
                .child(controls)
                .child(col().grow(1.).min_h(0.).key("workspace").child(content)),
            vec![],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readable_type_and_focus_across_themes() {
        let lum = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        let ratio = |a, b| {
            let (x, y) = (lum(a), lum(b));
            (x.max(y) + 0.05) / (x.min(y) + 0.05)
        };
        for accent in [
            Accent::Ocean,
            Accent::Pine,
            Accent::Ochre,
            Accent::Iris,
            Accent::Rose,
        ] {
            for dark in [false, true] {
                let d = Design::new(
                    Appearance {
                        dark,
                        ..Default::default()
                    },
                    accent,
                    (1024., 720.),
                );
                let c = &d.kit.c;
                for bg in [c.bg_base, c.bg_deep, c.page] {
                    for role in [
                        Tone::Main,
                        Tone::Secondary,
                        Tone::Accent,
                        Tone::Good,
                        Tone::Warning,
                        Tone::Error,
                    ] {
                        let fg = d.color(role);
                        assert!(ratio(fg, bg) >= 4.5, "{fg:?} / {bg:?}");
                    }
                    assert!(ratio(c.border_focus, bg) >= 3.);
                }
                let surface = crate::kit::ButtonSkin::for_variant(&d.kit, ButtonVariant::Submit);
                assert!(ratio(surface.ink, surface.fill) >= 4.5);
            }
        }
    }
}
