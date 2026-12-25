//! Draws every part in every scheme, so none fails to, and leaves the pictures where `DITTO_PICTURES` says.

use std::{env, fs, io::BufWriter, path::PathBuf, time::Duration};

use compost_components::CompostComponents;
use compost_ui::testing::UiTest;

use crate::{
    Scheme, ditto_theme,
    kit::*,
    samples::{Sample, samples},
};

fn picture(sample: &Sample, scheme: Scheme, touch: bool) -> Vec<u8> {
    let look = sample.look.clone();
    let mut test = UiTest::new()
        .viewport(sample.width, sample.height)
        .scale_factor(1.0)
        .samples(4)
        .auto_advance(false)
        .rendered(CompostComponents)
        .content(move || {
            let look = look.clone();
            ditto_theme(move || {
                let look = look.clone();
                boxed()
                    .modifier(
                        Modifier::new()
                            .fill_max_size()
                            .background(Ditto::colors().surface),
                    )
                    .children(move || {
                        let look = look.clone();
                        boxed()
                            .modifier(Modifier::new().padding_all(Dp(20.0)))
                            .children(move || look());
                    });
            })
            .scheme(scheme)
            .touch(touch);
        });
    // The first frame only builds the page: what moves starts with the one after it.
    test.frame();
    // Long enough after its first frame for what waits, or slides into place, to have done so.
    test.frame();
    for _ in 0..12 {
        test.advance(Duration::from_millis(100));
        test.frame();
    }
    test.read_pixels()
}

#[test]
fn every_part_draws() {
    let into = env::var_os("DITTO_PICTURES").map(PathBuf::from);
    let only = env::var("DITTO_ONLY").ok();
    for sample in samples() {
        if only
            .as_ref()
            .is_some_and(|only| !only.split(',').any(|name| name == sample.name))
        {
            continue;
        }
        for scheme in [Scheme::Dark, Scheme::Light, Scheme::Contrast] {
            for touch in [false, true] {
                let pixels = picture(&sample, scheme, touch);
                assert!(!pixels.is_empty(), "{}", sample.name);
                let Some(into) = &into else { continue };
                fs::create_dir_all(into).expect("a directory for the pictures");
                let mut name = sample.name.to_owned();
                if scheme != Scheme::Dark {
                    name += &format!("-{scheme:?}");
                }
                if touch {
                    name += "-touch";
                }
                let file = fs::File::create(into.join(name + ".png")).expect("a picture");
                let mut encoder =
                    png::Encoder::new(BufWriter::new(file), sample.width, sample.height);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                encoder
                    .write_header()
                    .and_then(|mut writer| writer.write_image_data(&pixels))
                    .expect("a picture");
            }
        }
    }
}
