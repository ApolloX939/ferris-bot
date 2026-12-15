//! Reading the `sbz_ui` crafting guide from the inventory screen a server
//! sends.

use std::collections::BTreeMap;

use ferris_luanti::prelude::*;
use ferris_luanti::proto::formspec::TooltipTarget;

use crate::recipes::{Recipe, Stack};

/// The recipe arrow, between the ingredients and the results.
const ARROW: &str = "ui_crafting_arrow.png";

/// The picture of both "next" arrows: the page's and the recipe's.
const NEXT: &str = "ui_dir_icon.png";

/// The space between ingredient slots.
const SLOT_GAP: f32 = 0.1;

/// The item the guide is showing.
#[derive(Debug, PartialEq)]
pub struct Selected {
    pub item: String,
    /// Whether these are its usages rather than the recipes that make it.
    pub usage: bool,
    /// Which alternative is shown, counted from 1.
    pub index: u32,
    pub total: u32,
    /// `None` when there is nothing to show.
    pub recipe: Option<Recipe>,
}

/// What the inventory screen holds. Buttons are given by the names to press.
#[derive(Debug, Default)]
pub struct Screen {
    pub selected: Option<Selected>,
    /// The tab that opens the guide.
    pub guide_tab: Option<String>,
    /// Whether the guide is open.
    pub on_guide: bool,
    /// The categories of the item list, in order.
    pub categories: Vec<String>,
    pub selected_category: Option<String>,
    /// The items on this page of the list, each with its button.
    pub items: Vec<(String, String)>,
    /// The page of the list, and how many there are.
    pub page: (u32, u32),
    pub next_page: Option<String>,
    pub next_recipe: Option<String>,
}

/// Reads an inventory screen.
pub fn read(formspec: &str) -> Screen {
    let spec = Formspec::parse(formspec);
    let mut screen = Screen {
        page: (1, 1),
        ..Screen::default()
    };
    let list = item_list(&spec.elements);
    if let Some(list) = list {
        read_list(list, &mut screen);
    }
    let mut description = None;
    let mut alternative = (1, 1);
    let mut tooltips = BTreeMap::new();
    for element in all(&spec.elements) {
        match element {
            Element::Tooltip {
                target: TooltipTarget::Element(name),
                text,
                ..
            } => {
                tooltips.insert(name.as_str(), unescape_enriched(text));
            }
            Element::Label { text, .. } if unescape_enriched(text) == "Crafting Guide" => {
                screen.on_guide = true;
            }
            Element::ImageButton {
                texture,
                name,
                label,
                ..
            } => {
                if texture.starts_with("ui_craftguide_icon.png") {
                    screen.guide_tab = Some(name.clone());
                }
                let in_list = list.is_some_and(|list| all(list).contains(&element));
                if texture == NEXT && !in_list {
                    screen.next_recipe = Some(name.clone());
                }
                if let Some(place) = fraction(label) {
                    alternative = place;
                }
            }
            Element::Field { default, .. } => {
                let text = unescape_enriched(default);
                if let Some(item) = text.lines().find_map(|line| line.strip_prefix("ID: ")) {
                    description = Some((item.to_string(), text.starts_with("Ingredient:")));
                }
            }
            _ => {}
        }
    }
    screen.selected = description.map(|(item, usage)| Selected {
        item,
        usage,
        index: alternative.0,
        total: alternative.1,
        recipe: recipe(&spec.elements, &tooltips),
    });
    screen
}

/// Every element, those inside containers too.
fn all(elements: &[Element]) -> Vec<&Element> {
    placed(elements, (0.0, 0.0))
        .into_iter()
        .map(|(_, element)| element)
        .collect()
}

/// Every element but the containers, with where the containers put it.
fn placed(elements: &[Element], at: (f32, f32)) -> Vec<((f32, f32), &Element)> {
    let mut found = Vec::new();
    for element in elements {
        match element {
            Element::Container { pos, elements } => {
                found.extend(placed(elements, (at.0 + pos.x, at.1 + pos.y)));
            }
            Element::ScrollContainer { pos, elements, .. } => {
                found.extend(placed(elements, (at.0 + pos.x, at.1 + pos.y)));
            }
            Element::ItemImageButton { pos, .. } => {
                found.push(((at.0 + pos.x, at.1 + pos.y), element));
            }
            _ => found.push((at, element)),
        }
    }
    found
}

fn children(element: &Element) -> Option<&[Element]> {
    match element {
        Element::Container { elements, .. } | Element::ScrollContainer { elements, .. } => {
            Some(elements)
        }
        _ => None,
    }
}

fn is_category(element: &Element) -> bool {
    matches!(element, Element::ItemImageButton { name, .. } if name.starts_with("category_"))
}

/// The column of the item list: the innermost container holding both the
/// categories and the search box.
fn item_list(elements: &[Element]) -> Option<&[Element]> {
    for inner in elements.iter().filter_map(children) {
        let everything = all(inner);
        let searches = everything
            .iter()
            .any(|e| matches!(e, Element::Field { name, .. } if name == "searchbox"));
        if searches && everything.iter().any(|e| is_category(e)) {
            return Some(item_list(inner).unwrap_or(inner));
        }
    }
    None
}

fn read_list(list: &[Element], screen: &mut Screen) {
    let mut widest = 0.0;
    for element in all(list) {
        match element {
            Element::ItemImageButton {
                item, name, size, ..
            } => match name.strip_prefix("category_") {
                Some(category) => {
                    screen.categories.push(category.to_string());
                    // the selected one is drawn larger than the rest
                    if size.w > widest {
                        widest = size.w;
                        screen.selected_category = Some(category.to_string());
                    }
                }
                None => {
                    if let Some(item) = item.split(' ').next().filter(|i| !i.is_empty()) {
                        screen.items.push((item.to_string(), name.clone()));
                    }
                }
            },
            Element::ImageButton { texture, name, .. } if texture == NEXT => {
                screen.next_page = Some(name.clone());
            }
            Element::Label { text, .. } => {
                let text = unescape_enriched(text);
                if let Some((page, pages)) = text
                    .strip_prefix("Page: ")
                    .and_then(|rest| rest.split_once(" of "))
                    && let (Ok(page), Ok(pages)) = (page.parse(), pages.parse())
                {
                    screen.page = (page, pages);
                }
            }
            _ => {}
        }
    }
}

/// Two numbers with a slash between them, such as `2/29`.
fn fraction(label: &str) -> Option<(u32, u32)> {
    let (index, total) = label.split_once('/')?;
    Some((index.parse().ok()?, total.parse().ok()?))
}

/// The recipe shown: the row that has the arrow with its button, with the
/// ingredients before it and the results after.
fn recipe(elements: &[Element], tooltips: &BTreeMap<&str, String>) -> Option<Recipe> {
    for (place, element) in elements.iter().enumerate() {
        let Some(inner) = children(element) else {
            continue;
        };
        let arrow = inner
            .iter()
            .any(|e| matches!(e, Element::Image { texture, .. } if texture == ARROW));
        let how = inner.iter().find_map(|e| match e {
            Element::ImageButton { name, .. } => tooltips.get(name.as_str()),
            _ => None,
        });
        if let (true, Some(how)) = (arrow, how) {
            let (width, inputs) = grid(&elements[..place], tooltips);
            let outputs = slots(&elements[place + 1..], tooltips)
                .into_iter()
                .map(|(_, _, stack)| stack)
                .collect();
            return Some(Recipe {
                method: how.lines().next().unwrap_or_default().to_string(),
                width,
                inputs,
                outputs,
            });
        }
        if let Some(found) = recipe(inner, tooltips) {
            return Some(found);
        }
    }
    None
}

/// The filled slots, each with its place and width.
fn slots(elements: &[Element], tooltips: &BTreeMap<&str, String>) -> Vec<((f32, f32), f32, Stack)> {
    placed(elements, (0.0, 0.0))
        .into_iter()
        .filter_map(|(at, element)| {
            let Element::ItemImageButton {
                item,
                name,
                label,
                size,
                ..
            } = element
            else {
                return None;
            };
            // the item, then perhaps how many
            let mut words = item.split(' ');
            let mut item = words.next().filter(|i| !i.is_empty())?.to_string();
            let count = words.next().and_then(|c| c.parse().ok()).unwrap_or(1);
            if label == "G"
                && let Some(groups) = tooltips.get(name.as_str()).and_then(|t| groups(t))
            {
                item = groups;
            }
            Some((at, size.w, Stack { name: item, count }))
        })
        .collect()
}

/// The ingredient spec a group's tooltip describes.
fn groups(tooltip: &str) -> Option<String> {
    let text = tooltip
        .lines()
        .next()?
        .strip_prefix("Any item belonging to the ")?;
    let names = match text.strip_prefix("groups ") {
        Some(names) => names,
        None => text.strip_suffix(" group")?,
    };
    Some(format!("group:{}", names.replace(" and ", ",")))
}

/// The ingredients cut down to the rows and columns they use: how wide that
/// is, and the slots row by row.
fn grid(elements: &[Element], tooltips: &BTreeMap<&str, String>) -> (u8, Vec<Option<Stack>>) {
    let slots = slots(elements, tooltips);
    let left = slots.iter().map(|s| s.0.0).fold(f32::INFINITY, f32::min);
    let top = slots.iter().map(|s| s.0.1).fold(f32::INFINITY, f32::min);
    let cells: Vec<(usize, usize, Stack)> = slots
        .into_iter()
        .map(|((x, y), size, stack)| {
            let step = size + SLOT_GAP;
            let column = ((x - left) / step).round() as usize;
            let row = ((y - top) / step).round() as usize;
            (column, row, stack)
        })
        .collect();
    let width = cells.iter().map(|c| c.0 + 1).max().unwrap_or(0);
    let height = cells.iter().map(|c| c.1 + 1).max().unwrap_or(0);
    let mut inputs = vec![None; width * height];
    for (column, row, stack) in cells {
        inputs[row * width + column] = Some(stack);
    }
    (width as u8, inputs)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A string as a server sends it for a translation.
    fn translated(text: &str) -> String {
        format!("\x1b(T@sbz_ui){text}\x1bE")
    }

    fn slot(x: f32, y: f32, item: &str, name: &str, label: &str) -> String {
        format!("item_image_button[{x},{y};1,1;{item};{name};{label}]")
    }

    /// The item list: two categories, the first selected, and two items.
    fn browser(page: (u32, u32)) -> String {
        format!(
            "container[10,0]\
             item_image_button[0,0;1,1;sbz_resources:core_dust;category_most;]\
             item_image_button[1,0;0.8,0.8;sbz_resources:stone;category_nodes;]\
             label[0,1;{}]\
             item_image_button[0,2;0.75,0.75;a:one;i1;]\
             item_image_button[1,2;0.75,0.75;a:two 4;i2;]\
             field[0,3;3,1;searchbox;;]\
             image_button[0,4;1,1;ui_dir_icon.png;np;]\
             container_end[]",
            translated(&format!(
                "Page: \x1bF{}\x1bE of \x1bF{}\x1bE",
                page.0, page.1
            ))
        )
    }

    fn description(role: &str, item: &str) -> String {
        format!(
            "textarea[0,6;9,5;;;{}: A thing\n\n{}]",
            translated(role),
            translated(&format!("ID: \x1bF{item}\x1bE"))
        )
    }

    /// A screen with the guide showing `body`.
    pub fn screen(body: &str, page: (u32, u32)) -> String {
        format!(
            "formspec_version[7]size[18,13]container[0.3,0.3]\
             container[0,0]label[0,0.2;{}]{body}\
             image_button[0,12;1,1;ui_craftguide_icon.png;tab;]container_end[]\
             {}container_end[]",
            translated("Crafting Guide"),
            browser(page)
        )
    }

    /// The guide showing alternative `index` of `total` for `item`, made from
    /// `grid` (slots at their places) into `item`.
    pub fn showing(item: &str, role: &str, index: u32, total: u32, grid: &str) -> String {
        let pager = if total > 1 {
            format!(
                "image_button[0,4;0.5,0.5;ui_dir_icon.png;nr;]\
                 image_button[1,4;1.2,0.4;blank.png;_#;{index}/{total};;false]"
            )
        } else {
            String::new()
        };
        screen(
            &format!(
                "container[0,0.6]container[0,0]{grid}container_end[]\
                 container[3.45,1.05]image[0,0;1.1,1.1;ui_crafting_arrow.png]\
                 tooltip[how;{}]image_button[0.3,0.3;0.5,0.5;i.png;how;]container_end[]\
                 container[4.8,1.1]{}container_end[]container_end[]{pager}{}",
                translated("Crafting"),
                slot(0.0, 0.0, &format!("{item} 2"), "out", ""),
                description(role, item)
            ),
            (1, 1),
        )
    }

    fn stack(name: &str, count: u16) -> Option<Stack> {
        Some(Stack {
            name: name.to_string(),
            count,
        })
    }

    #[test]
    fn the_item_list_and_the_buttons_are_read() {
        let read = read(&screen("", (2, 17)));
        assert!(read.on_guide);
        assert_eq!(read.selected, None);
        assert_eq!(read.guide_tab.as_deref(), Some("tab"));
        assert_eq!(read.categories, ["most", "nodes"]);
        assert_eq!(read.selected_category.as_deref(), Some("most"));
        assert_eq!(
            read.items,
            [("a:one", "i1"), ("a:two", "i2")].map(|(a, b)| (a.to_string(), b.to_string()))
        );
        assert_eq!(read.page, (2, 17));
        assert_eq!(read.next_page.as_deref(), Some("np"));
        assert_eq!(read.next_recipe, None);
    }

    #[test]
    fn a_recipe_is_read_with_its_shape() {
        // an L: the grid is three wide, but only two columns are used
        let grid = [
            slot(1.1, 0.0, "a:stick", "g1", ""),
            slot(2.2, 0.0, "", "g2", ""),
            slot(1.1, 1.1, "a:iron 3", "g3", ""),
            slot(2.2, 1.1, "a:iron", "g4", ""),
        ]
        .concat();
        let selected = read(&showing("a:pick", "Result", 2, 3, &grid))
            .selected
            .expect("an item");
        assert_eq!(
            selected,
            Selected {
                item: "a:pick".to_string(),
                usage: false,
                index: 2,
                total: 3,
                recipe: Some(Recipe {
                    method: "Crafting".to_string(),
                    width: 2,
                    inputs: vec![
                        stack("a:stick", 1),
                        None,
                        stack("a:iron", 3),
                        stack("a:iron", 1),
                    ],
                    outputs: vec![stack("a:pick", 2).expect("a stack")],
                }),
            }
        );
    }

    #[test]
    fn a_group_ingredient_is_named_by_its_groups() {
        let grid = format!(
            "tooltip[g1;{}]{}tooltip[g2;{}]{}",
            translated("Any item belonging to the \x1bFwood\x1bE group"),
            slot(0.0, 0.0, "a:oak", "g1", "G"),
            translated("Any item belonging to the groups \x1bFwood and fuel\x1bE"),
            slot(1.1, 0.0, "a:oak 2", "g2", "G"),
        );
        let recipe = read(&showing("a:torch", "Result", 1, 1, &grid))
            .selected
            .and_then(|selected| selected.recipe)
            .expect("a recipe");
        assert_eq!(
            recipe.inputs,
            [stack("group:wood", 1), stack("group:wood,fuel", 2)]
        );
    }

    #[test]
    fn usages_and_an_item_with_neither_are_told_apart() {
        let grid = slot(0.0, 0.0, "a:one", "g", "");
        let usage = read(&showing("a:one", "Ingredient", 1, 1, &grid));
        assert!(usage.selected.expect("an item").usage);

        let body = format!(
            "container[0,0]label[0,1;{}]image[2,0;1.1,1.1;ui_crafting_arrow.png]\
             container_end[]{}",
            translated("No recipes"),
            description("Result", "a:one")
        );
        let none = read(&screen(&body, (1, 1))).selected.expect("an item");
        assert_eq!((none.index, none.total, none.recipe), (1, 1, None));
    }
}
