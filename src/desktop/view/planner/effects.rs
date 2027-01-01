use super::*;

const MORTAR: &str = "Destroy_Legendary_To_Damage";
const MIRROR: &str = "Convert_Vitality_Into_AP";
const EGG: &str = "AP_For_Dream_Shards_Stack";
const OGRE: &str = "Damage_Per_Vitality";
const GRASS: &str = "Temp_Dmg_Per_Health_Globe";

#[derive(Default)]
pub(super) struct Scenario {
    vitality: Option<u16>,
    orbs: Option<u16>,
    spent_groups: Option<u16>,
    lucky: bool,
}

fn legendary(goal: &Goal) -> bool {
    items::catalog_item(&goal.id).is_some_and(|it| it.rarity == "Legendary")
}

pub(super) fn mortar(goals: &[Goal]) -> Option<String> {
    if !goals.iter().any(|o| o.id == MORTAR) {
        return None;
    }
    let n = goals.iter().filter(|o| legendary(o)).count();
    Some(format!(
        "Mortar · {n} planned Legendaries destroyed · +{} DMG",
        50 * n
    ))
}

impl Scenario {
    fn effect(&self, o: &Goal, consumed: bool) -> String {
        if consumed && legendary(o) {
            return "Destroyed by the Mortar · effect inactive".into();
        }
        let name = items::name(&o.id);
        let mut effect=match o.id.as_str(){
        MIRROR => match self.vitality {
            Some(v)=>format!("+{:.1} DMG · +{:.1}% maximum health from Vitality instead of +{v}%",f32::from(v)*0.5,f32::from(v)*0.5),
            None=>"Each Vitality adds 0.5 DMG and 0.5% maximum health instead of 1%".into()
        },
        OGRE => match self.vitality {
            Some(v) => format!("+{} DMG from {v} Vitality · full groups of 10", o.count.saturating_mul(u64::from(v / 10))),
            None => format!("+{} DMG per 10 Vitality", o.count),
        },
        EGG => match self.spent_groups {
            Some(n) => format!("+{} DMG from {} qualifying shards spent",o.count.saturating_mul(u64::from(n)),u32::from(n)*150),
            None => format!("+{} DMG per 150 qualifying shards spent",o.count),
        },
        GRASS => match self.orbs{
            Some(n)=>format!("+{n} DMG · resets at Death’s Door"),
            None=>"+1 DMG per healing orb since the last Death’s Door".into()
        },
        "Defense_Heal"=>"Defense heals nearby heroes in combat every 5s at most. Amount depends on level and healing bonuses.".into(),
        _=>super::super::build::stack_effect(name,o.count)
            .or_else(||crate::descriptions::item(name)?.first().cloned())
            .unwrap_or_else(||"Effect unavailable".into())
    };
        if let Some(size) =
            items::catalog_item(&o.id).and_then(|it| items::set_size(&it.rarity, self.lucky))
            && let Some(bonus) = items::collection_bonus(&o.id)
        {
            if o.count >= size {
                effect.push_str(&format!("  ·  Collection: {bonus}"));
            } else {
                effect.push_str(&format!("  ·  {} more for {bonus}", size - o.count));
            }
        }
        effect
    }
}

pub(super) fn show(ui: &mut Ui, input: &Input, m: &mut Planner) {
    let goals = &m.draft.goals.items;
    ui.label(small("Object effects only. Assumptions reset on exit. Hero stats, consumables, fountains and other interactions are excluded."));
    if goals.is_empty() {
        ui.label("Add magical objects to preview their effects.");
        return;
    }
    let s = &mut m.scenario;
    let mut fields = Vec::new();
    if goals.iter().any(|o| o.id == MIRROR || o.id == OGRE) {
        fields.push(("Total Vitality (include bonuses)", &mut s.vitality));
    }
    if goals.iter().any(|o| o.id == GRASS) {
        fields.push(("Orbs since last Death’s Door", &mut s.orbs));
    }
    if goals.iter().any(|o| o.id == EGG) {
        fields.push(("Shards spent · groups of 150", &mut s.spent_groups));
    }
    let lucky = fields.len();
    m.cursor = (m.cursor as i32 + input.row).rem_euclid(lucky as i32 + 1) as usize;
    for (i, (label, value)) in fields.into_iter().enumerate() {
        ui.horizontal(|ui| {
            ui.add_sized(
                [260., 34.],
                Label::new(RichText::new(label).color(if i == m.cursor { GOLD } else { PAPER })),
            );
            let less = ui.add_sized([42., 34.], choice("−", false)).clicked();
            ui.add_sized(
                [84., 34.],
                Label::new(value.map_or("Unknown".into(), |v| v.to_string())),
            );
            let more = ui.add_sized([42., 34.], choice("+", false)).clicked();
            let clear = ui.add_sized([100., 34.], choice("Reset", false)).clicked();
            if less || more || clear {
                m.cursor = i;
            }
            if i == m.cursor {
                let step = input.step + i32::from(more) - i32::from(less);
                if clear || input.accept {
                    *value = None;
                } else if step != 0 {
                    *value = Some(value.map_or(0, |v| v.saturating_add_signed(step as i16)));
                }
            }
        });
    }
    let toggle = ui
        .add_sized(
            [300., 36.],
            choice(
                if s.lucky {
                    "Lucky Hans · Complete"
                } else {
                    "Lucky Hans · Off"
                },
                m.cursor == lucky,
            ),
        )
        .clicked();
    if toggle || m.cursor == lucky && (input.accept || input.step != 0) {
        m.cursor = lucky;
        s.lucky = !s.lucky;
    }
    ui.label(small(
        "Up / Down to focus · Left / Right to adjust · Select to reset or toggle",
    ));
    let summary = mortar(goals);
    if let Some(text) = &summary {
        ui.colored_label(GOLD, text);
    }
    ui.separator();
    ScrollArea::vertical()
        .id_salt("planned effects")
        .show(ui, |ui| {
            if input.scroll != 0. {
                ui.scroll_with_delta(vec2(0., input.scroll));
            }
            for o in goals.iter().filter(|o| o.id != MORTAR) {
                ui.label(title(&format!("{} ×{}", items::name(&o.id), o.count), 19.).color(GOLD));
                ui.label(s.effect(o, summary.is_some()));
                ui.add_space(6.);
            }
        });
}

#[test]
fn assumptions_are_optional_and_consumption_is_order_independent() {
    let goal = |id: &str, count| Goal {
        id: id.into(),
        count,
    };
    let mut s = Scenario::default();
    let grail = goal("Defense_Heal", 1);
    let mut list = [grail.clone(), goal(MORTAR, 1)];
    let summary = mortar(&list);
    list.reverse();
    assert_eq!(summary, mortar(&list));
    assert!(summary.unwrap().contains("+50 DMG"));
    assert!(s.effect(&grail, true).contains("inactive"));
    assert!(!s.effect(&grail, false).contains("inactive"));
    assert!(s.effect(&goal(GRASS, 1), false).contains("per healing orb"));
    s.orbs = Some(0);
    assert!(s.effect(&goal(OGRE, 2), false).starts_with("+2 DMG per"));
    assert!(s.effect(&goal(EGG, 2), false).starts_with("+2 DMG per"));
    s.spent_groups = Some(4);
    assert!(
        s.effect(&goal(EGG, 2), false)
            .starts_with("+8 DMG from 600")
    );
    s.vitality = Some(9);
    assert!(s.effect(&goal(OGRE, 2), false).starts_with("+0 DMG from"));
    s.vitality = Some(31);
    assert!(s.effect(&goal(OGRE, 2), false).starts_with("+6 DMG from"));
    assert!(s.effect(&goal(GRASS, 1), false).starts_with("+0 DMG"));
    assert!(
        s.effect(&goal(MIRROR, 1), false)
            .starts_with("+15.5 DMG · +15.5%")
    );
    let tears = goal("Healing_Effect", 4);
    assert!(s.effect(&tears, false).contains("1 more"));
    s.lucky = true;
    let effect = s.effect(&tears, false);
    assert!(effect.contains("+100%") && effect.contains("+30 Vitality"));
}
