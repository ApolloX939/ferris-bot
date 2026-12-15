//! Choosing how to make an item with what the bot can do by hand in Skyblock:
//! Zero: craft in its inventory and punch the core.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::recipes::Recipe;

/// Where everything starts: it is in the world already, and punching it does
/// not use it up.
const CORE: &str = "sbz_resources:the_core";

/// The method that gathers from the core.
const PUNCHING: &str = "Punching";

/// The methods that need nothing but the bot's inventory.
const CRAFTING: [&str; 2] = ["Crafting", "Mixing"];

/// What fills each group ingredient.
pub type Members = BTreeMap<String, BTreeSet<String>>;

/// One thing to do.
#[derive(Debug, PartialEq, Eq)]
pub struct Step {
    pub method: String,
    pub output: String,
    /// How many of the output this gives.
    pub made: u32,
    /// What goes in, all told; nothing when punching the core.
    pub inputs: Vec<(String, u32)>,
}

/// How to make an item from nothing.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    /// In an order they can be done in.
    pub steps: Vec<Step>,
    /// What is made and not needed.
    pub surplus: Vec<(String, u32)>,
}

/// The way to `count` of `target` with the fewest things punched from the
/// core, then the fewest crafting steps.
pub fn plan(
    recipes: &[Recipe],
    members: &Members,
    target: &str,
    count: u32,
) -> Result<Plan, String> {
    let chosen = choose(recipes, members, target)
        .ok_or_else(|| format!("there is no way to make {target} by hand"))?;
    let mut needed = BTreeMap::from([(target.to_string(), count)]);
    let mut plan = Plan {
        steps: Vec::new(),
        surplus: Vec::new(),
    };
    // Each choice takes only what was chosen before it, so going backwards
    // meets an item after everything that needs it.
    for choice in chosen.iter().rev() {
        let Some(&need) = needed.get(&choice.output) else {
            continue;
        };
        let times = need.div_ceil(choice.made);
        let made = times * choice.made;
        if made > need {
            plan.surplus.push((choice.output.clone(), made - need));
        }
        let inputs: Vec<(String, u32)> = choice
            .inputs
            .iter()
            .map(|(input, count)| (input.clone(), count * times))
            .collect();
        for (input, count) in &inputs {
            *needed.entry(input.clone()).or_default() += count;
        }
        plan.steps.push(Step {
            method: choice.method.clone(),
            output: choice.output.clone(),
            made,
            inputs,
        });
    }
    plan.steps.reverse();
    plan.surplus.reverse();
    Ok(plan)
}

/// The recipe picked for an item.
struct Choice {
    method: String,
    output: String,
    /// How many one go gives.
    made: u32,
    /// What one go takes.
    inputs: Vec<(String, u32)>,
}

/// What one of an item takes: punches, then crafting goes, both shared out
/// when one go makes several.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct Cost {
    punches: f64,
    goes: f64,
}

/// Settles on a recipe for one item after another, cheapest first, until
/// `target` has one. A recipe is only looked at once all it takes is settled,
/// which is why no choice can lead back to itself.
fn choose(recipes: &[Recipe], members: &Members, target: &str) -> Option<Vec<Choice>> {
    let mut costs = BTreeMap::<String, Cost>::new();
    let mut chosen = Vec::new();
    while !costs.contains_key(target) {
        let (cost, choice) = recipes
            .iter()
            .filter_map(|recipe| priced(recipe, members, &costs))
            .min_by(|a, b| {
                let order = a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal);
                order.then_with(|| a.1.output.cmp(&b.1.output))
            })?;
        costs.insert(choice.output.clone(), cost);
        chosen.push(choice);
    }
    Some(chosen)
}

/// The cost of a recipe the bot can do now, for an item not yet settled.
fn priced(
    recipe: &Recipe,
    members: &Members,
    costs: &BTreeMap<String, Cost>,
) -> Option<(Cost, Choice)> {
    let output = recipe.outputs.first()?;
    if costs.contains_key(&output.name) || output.name == CORE {
        return None;
    }
    let mut cost = Cost {
        punches: 0.0,
        goes: 0.0,
    };
    let mut inputs = BTreeMap::<String, u32>::new();
    if recipe.method == PUNCHING {
        if !recipe.inputs.iter().flatten().all(|i| i.name == CORE) {
            return None;
        }
        cost.punches = f64::from(output.count);
    } else if CRAFTING.contains(&recipe.method.as_str()) {
        cost.goes = 1.0;
        for input in recipe.inputs.iter().flatten() {
            // the cheapest of those that would do
            let names = match members.get(&input.name) {
                Some(members) => members.iter().collect(),
                None => vec![&input.name],
            };
            let (name, each) = names
                .into_iter()
                .filter_map(|name| Some((name, *costs.get(name)?)))
                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))?;
            cost.punches += each.punches * f64::from(input.count);
            cost.goes += each.goes * f64::from(input.count);
            *inputs.entry(name.clone()).or_default() += u32::from(input.count);
        }
    } else {
        return None;
    }
    let made = u32::from(output.count);
    cost.punches /= f64::from(made);
    cost.goes /= f64::from(made);
    Some((
        cost,
        Choice {
            method: recipe.method.clone(),
            output: output.name.clone(),
            made,
            inputs: inputs.into_iter().collect(),
        },
    ))
}

impl fmt::Display for Plan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let list = |items: &[(String, u32)]| {
            let items: Vec<String> = items.iter().map(|(n, c)| format!("{c} x {n}")).collect();
            items.join(", ")
        };
        for (number, step) in self.steps.iter().enumerate() {
            let number = number + 1;
            let (method, made, output) = (&step.method, step.made, &step.output);
            if step.method == PUNCHING {
                writeln!(f, "{number}. {method} the core: {made} x {output}")?;
            } else {
                let inputs = list(&step.inputs);
                writeln!(f, "{number}. {method}: {inputs} -> {made} x {output}")?;
            }
        }
        if !self.surplus.is_empty() {
            writeln!(f, "Left over: {}", list(&self.surplus))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipes::Stack;

    /// A recipe taking one of each input, each in a slot of its own.
    fn recipe(method: &str, inputs: &[&str], output: &str, made: u16) -> Recipe {
        let stack = |name: &str, count| Stack {
            name: name.to_string(),
            count,
        };
        Recipe {
            method: method.to_string(),
            width: 3,
            inputs: inputs.iter().map(|name| Some(stack(name, 1))).collect(),
            outputs: vec![stack(output, made)],
        }
    }

    fn punch(output: &str) -> Recipe {
        recipe(PUNCHING, &[CORE], output, 1)
    }

    fn step(method: &str, output: &str, made: u32, inputs: &[(&str, u32)]) -> Step {
        Step {
            method: method.to_string(),
            output: output.to_string(),
            made,
            inputs: inputs.iter().map(|(n, c)| (n.to_string(), *c)).collect(),
        }
    }

    fn planned(recipes: &[Recipe], target: &str, count: u32) -> Plan {
        plan(recipes, &Members::new(), target, count).expect("a plan")
    }

    #[test]
    fn the_steps_come_in_order_with_their_totals() {
        let recipes = [
            punch("dust"),
            recipe("Mixing", &["dust", "dust"], "blob", 1),
            recipe("Crafting", &["blob", "blob"], "plate", 4),
        ];
        let plan = planned(&recipes, "plate", 5);
        assert_eq!(
            plan.steps,
            [
                step(PUNCHING, "dust", 8, &[]),
                step("Mixing", "blob", 4, &[("dust", 8)]),
                step("Crafting", "plate", 8, &[("blob", 4)]),
            ]
        );
        assert_eq!(plan.surplus, [("plate".to_string(), 3)]);
    }

    #[test]
    fn the_way_with_fewer_punches_is_taken_and_circles_are_not() {
        let recipes = [
            punch("dust"),
            // two ways to a block: the cheaper one wins
            recipe("Mixing", &["dust", "dust", "dust"], "block", 1),
            recipe("Crafting", &["dust", "dust"], "block", 1),
            // unpacking a block gives dust back: a circle, not a source
            recipe("Mixing", &["block"], "dust", 9),
        ];
        assert_eq!(
            planned(&recipes, "block", 1).steps,
            [
                step(PUNCHING, "dust", 2, &[]),
                step("Crafting", "block", 1, &[("dust", 2)]),
            ]
        );
    }

    #[test]
    fn a_group_is_filled_by_its_cheapest_member() {
        let recipes = [
            punch("dust"),
            recipe("Mixing", &["dust", "dust", "dust"], "iron_wood", 1),
            recipe("Mixing", &["dust"], "oak", 1),
            recipe("Crafting", &["group:wood"], "door", 1),
        ];
        let members = Members::from([(
            "group:wood".to_string(),
            ["iron_wood", "oak"].map(String::from).into(),
        )]);
        let plan = plan(&recipes, &members, "door", 1).expect("a plan");
        assert_eq!(plan.steps[2], step("Crafting", "door", 1, &[("oak", 1)]));
    }

    #[test]
    fn what_needs_a_machine_cannot_be_planned() {
        let recipes = [
            punch("dust"),
            recipe("Crushing", &["dust"], "powder", 1),
            recipe("Crafting", &["powder"], "paint", 1),
            // punching anything but the core needs it placed first
            recipe(PUNCHING, &["emitter"], "spark", 1),
        ];
        for target in ["paint", "spark", "nothing"] {
            let error = plan(&recipes, &Members::new(), target, 1).expect_err("no plan");
            assert!(error.contains(target), "{error}");
        }
    }

    #[test]
    fn a_plan_reads_as_instructions() {
        let recipes = [punch("dust"), recipe("Mixing", &["dust"], "blob", 2)];
        assert_eq!(
            planned(&recipes, "blob", 1).to_string(),
            "1. Punching the core: 1 x dust\n\
             2. Mixing: 1 x dust -> 2 x blob\n\
             Left over: 1 x blob\n"
        );
    }
}
