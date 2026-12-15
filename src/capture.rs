//! Walking a few screens of the `sbz_ui` crafting guide, to see what a server
//! really sends. It only presses buttons that change what is shown.

use ferris_luanti::prelude::*;

/// What to press on a screen.
enum Press {
    /// The button with this picture, the smallest if there are several.
    Picture(&'static str),
    /// Search the item list for this.
    Search(&'static str),
    /// The button showing this item.
    Item(&'static str),
    Nothing,
}

/// The screens in the order they are seen, and the way from each to the next.
const STEPS: [(&str, Press); 7] = [
    ("00-inventory", Press::Picture("ui_craftguide_icon.png")),
    ("01-guide", Press::Search("core_dust")),
    ("02-found-core-dust", Press::Item("sbz_resources:core_dust")),
    // core dust is made in two ways: the recipe arrow is the small one
    ("03-recipe-1", Press::Picture("ui_dir_icon.png")),
    ("04-recipe-2", Press::Search("robotic_arm")),
    (
        "05-found-robotic-arm",
        Press::Item("sbz_resources:robotic_arm"),
    ),
    // one of its ingredients is a group
    ("06-group-recipe", Press::Nothing),
];

/// A screen to keep, and what to press on it to get the next.
pub struct Shot {
    pub name: &'static str,
    /// The answer to the inventory screen; `None` when the button wanted is
    /// not on it, or nothing is left to press.
    pub press: Option<Submission>,
}

/// How far the walk has got.
#[derive(Debug, Default)]
pub struct Capture {
    step: usize,
}

impl Capture {
    /// Takes the inventory screen as it now is, or `None` once all is seen.
    pub fn screen(&mut self, formspec: &str) -> Option<Shot> {
        let (name, wanted) = STEPS.get(self.step)?;
        let mut form = Form::new(Formspec::parse(formspec));
        let press = press(&mut form, wanted);
        if press.is_some() || matches!(wanted, Press::Nothing) {
            self.step += 1;
        }
        Some(Shot { name, press })
    }
}

fn press(form: &mut Form, wanted: &Press) -> Option<Submission> {
    let elements = &form.formspec().elements;
    let button = match *wanted {
        Press::Picture(picture) => picture_button(elements, picture),
        Press::Search(term) => {
            let button = picture_button(elements, "ui_search_icon.png");
            if !form.set_text("searchbox", term) {
                return None;
            }
            button
        }
        Press::Item(item) => item_button(elements, item),
        Press::Nothing => None,
    }?;
    form.press(&button)
}

/// Every element, those inside containers too.
fn all(elements: &[Element]) -> Vec<&Element> {
    let mut found = Vec::new();
    for element in elements {
        match element {
            Element::Container { elements, .. } | Element::ScrollContainer { elements, .. } => {
                found.extend(all(elements));
            }
            _ => found.push(element),
        }
    }
    found
}

/// The name of the smallest button with this picture.
fn picture_button(elements: &[Element], picture: &str) -> Option<String> {
    all(elements)
        .into_iter()
        .filter_map(|element| match element {
            Element::ImageButton {
                texture,
                name,
                size,
                ..
            } if texture == picture => Some((size.w, name)),
            _ => None,
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, name)| name.clone())
}

/// The name of a button showing this item.
fn item_button(elements: &[Element], wanted: &str) -> Option<String> {
    all(elements).into_iter().find_map(|element| match element {
        // the item may come with a count after it; a category of the item list
        // has an item for its picture, but is not that item
        Element::ItemImageButton { item, name, .. }
            if item.split(' ').next() == Some(wanted) && !name.starts_with("category_") =>
        {
            Some(name.clone())
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAB: &str = "image_button[0,0;1,1;ui_craftguide_icon.png;tab;]";

    /// Every button the walk wants, some of them inside a container. The
    /// page arrow and the recipe arrow look alike but for their size, and a
    /// category of the item list has an item for its picture.
    const REST: &str = "container[1,1]\
        field[0,0;4,1;searchbox;;]\
        image_button[4,0;1,1;ui_search_icon.png;find;]\
        item_image_button[0,0;1,1;sbz_resources:core_dust;category_most;]\
        item_image_button[0,1;1,1;sbz_resources:core_dust;dust;]\
        item_image_button[1,1;1,1;sbz_resources:robotic_arm;arm;]\
        image_button[0,2;1,1;ui_dir_icon.png;page;]\
        image_button[0,3;0.5,0.5;ui_dir_icon.png;other;]\
        container_end[]";

    #[test]
    fn the_guide_is_walked_in_order() {
        let screen = format!("{TAB}{REST}");
        let mut capture = Capture::default();
        for (name, button, search) in [
            ("00-inventory", "tab", ""),
            ("01-guide", "find", "core_dust"),
            ("02-found-core-dust", "dust", ""),
            ("03-recipe-1", "other", ""),
            ("04-recipe-2", "find", "robotic_arm"),
            ("05-found-robotic-arm", "arm", ""),
        ] {
            let shot = capture.screen(&screen).expect("more to see");
            assert_eq!(shot.name, name);
            let press = shot.press.expect("a press");
            assert!(press.fields.contains_key(button), "{name}");
            assert_eq!(press.fields["searchbox"], search, "{name}");
        }
        let last = capture.screen(&screen).expect("the last screen");
        assert_eq!(last.name, "06-group-recipe");
        assert!(last.press.is_none());
        assert!(capture.screen(&screen).is_none());
    }

    #[test]
    fn it_waits_for_a_screen_that_has_the_button() {
        let mut capture = Capture::default();
        let early = capture.screen("size[8,9]").expect("a screen");
        assert_eq!(early.name, "00-inventory");
        assert!(early.press.is_none());
        let next = capture.screen(TAB).expect("a screen");
        assert_eq!(next.name, "00-inventory");
        assert!(next.press.is_some());
    }
}
