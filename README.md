# compost-ditto-components

The components of the ditto design standard, for [Compost](https://github.com/isycat/compost).

Every part is the same part `compose-lib-ditto` has for Compose: the same names, sizes, colours and behaviour. Where a
part misbehaves, the fault is most likely Compost's, and is mended there.

This version follows compose-lib commit
[`c86ca4a`](https://github.com/isycat/compose-lib/commit/c86ca4a), and later ones in five things: `613a661` in what
Enter does in a value's field, `32746d4` and `8d6af42` in the file picker's menu, mouse buttons and keyboard, `d44b457` and `3a7ec8e` in the
fill of a number's field and how it is dragged, `1ad7f68` and `1fbe3c4` in the headings that fold, and `2b05ac1`, `d643d4a`,
`c820208` and `a440e62` in the shortcuts of menus and tooltips, drawn as keys. One thing differs: with no
file chosen yet, Home and End in the file picker go to the first and the last row, where compose-lib goes to the opposite one.
`DITTO_PICTURES=<directory> cargo test gallery`
draws every part as compose-lib's `GalleryTest` does, to compare the two.

## Setup

```sh
cargo add compost-ditto-components compost-ui@0.3
cargo add compost-ui-components@0.3 --rename compost-components
```

A window's content goes inside one `ditto_theme`. It brings its own fonts, colours and sizes.

```rust
use compost_components::ComponentsPackage;
use compost_ditto_components::{button, ditto_theme, field, panel};
use compost_ui::{EntryPoint, compost, remember};

#[compost]
fn app() {
    ditto_theme(|| {
        panel("Part", || {
            let name = remember(|| "bearing-block".to_owned());
            field(name.get(), move |typed| name.set(typed), "Name");
            button("Save", || {});
        });
    });
}

# fn run() -> EntryPoint {
EntryPoint::new(app).package(ComponentsPackage)
# }
```

`scheme`, `touch`, `fonts`, `reduce_motion`, `blur_dialogs` and `words` on `ditto_theme` change all parts at once.

## What is in it

| For | Parts |
| :-- | :-- |
| Pressing and choosing | `press_pad`, `button`, `icon_button`, `split_button`, `switch`, `checkbox`, `mode_selector`, `segmented_choice`, `menu`, `context_menu` |
| Typing | `field`, `number_field`, `axis_field`, `triple_field`, `select_field`, `pick_field`, `colour_field`, `key_field`, `search_field`, `date_field`, `code_editor` |
| Lists | `item_list`, `nested_list`, `reorder_list`, `tree`, `tabular_list`, `table` |
| Views | `view_tabs` for tabs on a page, `view_switch` for a floating bar |
| A window | `title_bar`, `tabs`, `split`, `nav_rail`, `status_line`, `panel_area`, `action_bar`, `preferences`, `start_page` |
| Over a view | `handles`, `view_cube`, `dimension_text`, `rulers`, `timeline`, `time_ruler`, `node_graph` |
| Saying something | `dialog`, `popover`, `tooltip`, `notice_bar`, `status_bubble`, `jobs_list`, `loading_mark`, `empty_state` |
| Files | `file_picker`, `drop_target`, `drop_zone` |

Each is documented with what it takes. The `samples` feature adds every part with everything it takes, for a program's
own gallery of them.

## Releasing

Set the version in `Cargo.toml`, commit it, and push the tag `v<version>`. The release workflow waits until crates.io has
the Compost crates it needs, then publishes the crate with the Actions secret `ISYCAT_CRATES_TOKEN`.

## Licence

AGPL-3.0-only. The fonts in `fonts` have licences of their own beside them.
