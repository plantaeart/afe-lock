//! The guard, the app's mascot: its faces tell the state (S-UI-002 D4).

use std::sync::{Arc, LazyLock};

use gpui_kit::{Image, ImageFormat, IntoElement, Styled as _, img, px};

macro_rules! faces {
    ($($face:ident => $path:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Face {
            $($face,)*
        }

        impl Face {
            pub const ALL: &[Face] = &[$(Face::$face),*];
            const SVG: &[&[u8]] = &[$(include_bytes!(concat!("../../../assets/", $path))),*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Face::$face => stringify!($face),)*
                }
            }
        }
    };
}

faces! {
    // Also the logo, shown while something is locked.
    Roar => "logo/afe-lock.svg",
    Cool => "mascot/cool.svg",
    Dizzy => "mascot/dizzy.svg",
    Flames => "mascot/flames.svg",
    Focused => "mascot/focused.svg",
    Frown => "mascot/frown.svg",
    Glare => "mascot/glare.svg",
    Grit => "mascot/grit.svg",
    Happy => "mascot/happy.svg",
    Laughing => "mascot/laughing.svg",
    Love => "mascot/love.svg",
    Party => "mascot/party.svg",
    Proud => "mascot/proud.svg",
    Red => "mascot/red.svg",
    Sad => "mascot/sad.svg",
    Shush => "mascot/shush.svg",
    Sleeping => "mascot/sleeping.svg",
    Squint => "mascot/squint.svg",
    Stare => "mascot/stare.svg",
    Steam => "mascot/steam.svg",
    Surprised => "mascot/surprised.svg",
    Suspicious => "mascot/suspicious.svg",
    Thinking => "mascot/thinking.svg",
    Vein => "mascot/vein.svg",
    Watchful => "mascot/watchful.svg",
    Wink => "mascot/wink.svg",
    Yawning => "mascot/yawning.svg",
}

pub fn face(face: Face, size: f32) -> impl IntoElement {
    static IMAGES: LazyLock<Vec<Arc<Image>>> = LazyLock::new(|| {
        Face::SVG
            .iter()
            .map(|svg| Arc::new(Image::from_bytes(ImageFormat::Svg, svg.to_vec())))
            .collect()
    });
    img(Arc::clone(&IMAGES[face as usize]))
        .flex_none()
        .size(px(size))
}
