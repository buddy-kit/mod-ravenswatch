//! Local targets are separate from imported files, recordings and shared preferences.
pub(crate) mod sync;
use crate::{Result, heroes, items};
use buddy_plugin_api::build::Build;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, path::PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    pub id: String,
    pub count: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Goals {
    pub hero: String,
    pub talents: Vec<String>,
    pub items: Vec<Goal>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct Plan {
    pub name: String,
    pub goals: Goals,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub slots: std::collections::BTreeMap<String, u8>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub tiers: std::collections::BTreeMap<String, String>,
    pub favorite: bool,
    pub active: bool,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub sync: Option<sync::Revision>,
    #[serde(default, skip_serializing_if="std::ops::Not::not")]
    pub pinned: bool,
}

fn path() -> Result<PathBuf> {
    Ok(crate::paths::current()?.config.join("builds-v1.json"))
}
pub fn load() -> Result<Vec<Plan>> {
    load_at(&path()?)
}
pub(crate) fn load_at(p: &std::path::Path) -> Result<Vec<Plan>> {
    if !p.try_exists()? {
        return Ok(vec![]);
    }
    if fs::metadata(&p)?.len() > 4 * 1024 * 1024 {
        return Err("Build library too large".into());
    }
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}
pub(crate) fn replace(expected: &[Plan], plans: &[Plan]) -> Result<()> {
    replace_at(&path()?, expected, plans)
}
pub(crate) fn replace_at(path: &std::path::Path, expected: &[Plan], plans: &[Plan]) -> Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let lock = fs::OpenOptions::new().create(true).truncate(false).write(true).open(path.with_extension("lock"))?;
    lock.try_lock().map_err(|_| "Build library busy. Retry.")?;
    sync::recover(path).map_err(|e|e.to_string())?;
    if load_at(path)? != expected { return Err("Builds changed. Refresh and retry.".into()); }
    let bytes = serde_json::to_vec(plans)?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err("Build library full".into());
    }
    crate::library::atomic(path, &bytes)
}
impl Plan {
    pub fn import(b: Build) -> Result<Self> {
        if b.build_version != 1 {
            return Err("Unsupported Ravenswatch build version".into());
        }
        let plan = Self {
            name: b.name,
            goals: serde_json::from_value(b.build)?,
            ..Default::default()
        };
        plan.check()?;
        Ok(plan)
    }
    pub fn export(&self) -> Result<Build> {
        self.check()?;
        let b = Build {
            format: "buddy.build".into(),
            version: 1,
            plugin: "ravenswatch".into(),
            build_version: 1,
            name: self.name.clone(),
            build: serde_json::to_value(&self.goals)?,
        };
        Ok(Build::parse(&serde_json::to_vec(&b)?, "ravenswatch")?)
    }
    pub fn check(&self) -> Result<()> {
        let g = &self.goals;
        if self.name.trim().is_empty()
            || self.name.chars().count() > 80
            || self.name.chars().any(char::is_control)
        {
            return Err("Enter a name of 1–80 characters".into());
        }
        if g.talents.is_empty() && g.items.is_empty() {
            return Err("Choose a talent or magical object".into());
        }
        let (_, talents) = heroes::plan_catalog()
            .find(|(h, _)| *h == g.hero)
            .ok_or("Unknown hero")?;
        let catalog: Vec<_> = talents.collect();
        let mut seen = HashSet::new();
        for name in &g.talents {
            if !seen.insert(name) || !catalog.iter().any(|(n, _, _)| n == name) {
                return Err(format!("Unknown or repeated talent: {name}").into());
            }
        }
        seen.clear();
        for goal in &g.items {
            if !seen.insert(&goal.id)
                || !(1..=99).contains(&goal.count)
                || (goal.count > 1 && items::unique_object(&goal.id))
                || !items::catalog_item(&goal.id).is_some_and(|it| it.rarity != "Powerups")
            {
                return Err(format!("Check object or stack: {}", goal.id).into());
            }
        }
        Ok(())
    }
}

use crate::coach::{Advice, AdviceKind, Row};

pub fn guidance(row: &Row, base: Advice) -> Advice {
    use std::time::{Duration, Instant};
    let mirror = base.kind == AdviceKind::Info && base.title == "Magic Mirror · Duplicate";
    if (!mirror && !matches!(
        base.kind,
        AdviceKind::Suggested
            | AdviceKind::Equal
            | AdviceKind::Slot(_)
            | AdviceKind::Reroll
            | AdviceKind::OfferedTalent
    )) || !crate::party::personal_menu(row)
        || row.contains_key("transformed_hero")
        || row.get("selection_blocked").is_some_and(|v| v == true)
    {
        return base;
    }
    let Some(hero) = heroes::identify(row) else {
        return base;
    };
    thread_local! {static ACTIVE:std::cell::RefCell<Option<(Instant,Vec<Plan>)>>=const{std::cell::RefCell::new(None)};}
    ACTIVE
        .with_borrow_mut(|cache| {
            if cache
                .as_ref()
                .is_none_or(|(t, _)| t.elapsed() > Duration::from_secs(1))
            {
                let targets = load()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|p| p.active && p.check().is_ok())
                    .collect();
                *cache = Some((Instant::now(), targets));
            }
            let plan = cache
                .as_ref()?
                .1
                .iter()
                .find(|p| p.goals.hero == hero.name)?;
            targeted(row, plan, &base)
        })
        .unwrap_or(base)
}

fn targeted(row: &Row, plan: &Plan, base: &Advice) -> Option<Advice> {
    let g = &plan.goals;
    if base.kind == AdviceKind::Info {
        return mirror_budget(row, g);
    }
    if heroes::identify(row)?.name != g.hero || items::prioritize_survival(row) {
        return None;
    }
    if row.get("skill_menu").and_then(|v| v.as_u64()) == Some(1) {
        let talent = heroes::target_talent(row, &g.talents)?;
        return Some(Advice {
            kind: AdviceKind::Suggested,
            pair: None,
            title: format!("Suggested · {talent}"),
            detail: format!("Target · {}", plan.name),
        });
    }
    if !matches!(base.kind, AdviceKind::Slot(_) | AdviceKind::Equal)
        || row.get("inventory_status")?.as_str()? != "reconciled"
        || row.get("shop").is_some_and(|s| s == 1)
    {
        return None;
    }
    let ids = crate::item_coach::verified_ids(row)?;
    if crate::item_coach::conflicts_with_ownership(row, &ids) {
        return None;
    }
    let counts = row.get("item_stacks")?.as_object()?;
    for pick in items::rank(row, &ids).ok()? {
        let Some(goal) = g.items.iter().find(|it| it.id == pick.id) else {
            continue;
        };
        let n = match counts.get(pick.id) {
            Some(v) => v.as_u64()?,
            None => 0,
        };
        if n >= goal.count {
            continue;
        }
        let slot = ids.iter().position(|id| id == pick.id)? + 1;
        return Some(Advice {
            kind: AdviceKind::Slot(slot),
            pair: None,
            title: format!("Pick {slot}  ·  {}", items::name(pick.id)),
            detail: format!("Target · {n}/{} owned · {}", goal.count, pick.reason),
        });
    }
    None
}

#[test]
fn missing_stacks_only_on_confirmed_offers() {
    use serde_json::json;
    let mut r = json!({"hero_name":"Beowulf","selection_screen":"SelectionMenu","item_menu":1,
 "selection_kind":"item_or_reward","stock_sources":"owner_resource|owner_resource|owner_resource",
 "stock_probe":"Damage_Per_Cursed_Over_Legendary|Dash_Apply_Vulnerable|Extra_MO_Choice",
 "inventory_status":"reconciled","chapter":0,"rerolls":1,"item_stacks":{}});
    let p = Plan {
        name: "Night".into(),
        goals: Goals {
            hero: "Beowulf".into(),
            items: vec![Goal {
                id: "Dash_Apply_Vulnerable".into(),
                count: 1,
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let base = crate::item_coach::recommend(r.as_object().unwrap()).unwrap();
    let pick = |r: &serde_json::Value| targeted(r.as_object().unwrap(), &p, &base);
    assert_eq!(pick(&r).unwrap().kind, AdviceKind::Slot(2));
    r["item_stacks"]["Dash_Apply_Vulnerable"] = json!(1);
    assert!(pick(&r).is_none());
    r["item_stacks"] = json!({});
    r["inventory_status"] = json!("partial");
    assert!(pick(&r).is_none());
    r["inventory_status"] = json!("reconciled");
    r["hp"] = json!(10);
    r["max_hp"] = json!(100);
    assert!(pick(&r).is_none());
    r["hp"] = json!(100);
    r["stock_sources"] = json!("unknown");
    assert!(pick(&r).is_none());
}

#[test]
fn unique_goals_cannot_be_stacked_or_recommended_twice() {
    let mut p = Plan {
        name: "Orbs".into(),
        ..Default::default()
    };
    p.goals.hero = "Beowulf".into();
    let grass = "Temp_Dmg_Per_Health_Globe";
    p.goals.items.push(Goal { id: grass.into(), count: 2 });
    assert!(p.check().is_err());
    p.goals.items[0].count = 1;
    p.check().unwrap();
    let mut r = serde_json::json!({"hero_name":"Beowulf","selection_screen":"SelectionMenu",
        "item_menu":1,"selection_kind":"item_or_reward","stock_sources":"owner_resource|owner_resource",
        "stock_probe":"Temp_Dmg_Per_Health_Globe|Dash_Apply_Vulnerable",
        "inventory_status":"reconciled","item_stacks":{}});
    let base = crate::item_coach::recommend(r.as_object().unwrap()).unwrap();
    let pick = |r: &serde_json::Value| targeted(r.as_object().unwrap(), &p, &base);
    assert_eq!(pick(&r).unwrap().kind, AdviceKind::Slot(1));
    r["item_stacks"][grass] = serde_json::json!(1);
    assert!(pick(&r).is_none());
    assert!(crate::item_coach::recommend(r.as_object().unwrap()).is_none());
    assert!(crate::item_coach::available_items(r.as_object().unwrap()).is_some());
}

#[test]
fn starter_target_respects_rank_and_hero() {
    use serde_json::json;
    let mut r = json!({"hero_name":"Pied Piper","skill_menu":1,"talent_stage":"starting",
 "candidate_1":"SpecialStaticZone","candidate_2":"TraitMoreControllablePets",
 "candidate_3":"DefenseArmorQuest","candidate_4":"AttackMoveSpeed","hero_rank":5});
    let p = Plan {
        name: "Night".into(),
        goals: Goals {
            hero: "Pied Piper".into(),
            talents: vec!["Virtuoso".into()],
            ..Default::default()
        },
        ..Default::default()
    };
    let base = crate::coach::recommend(r.as_object().unwrap()).unwrap();
    let pick = |r: &serde_json::Value| targeted(r.as_object().unwrap(), &p, &base);
    assert!(pick(&r).unwrap().title.contains("Virtuoso"));
    r["hero_rank"] = json!(1);
    assert!(pick(&r).is_none());
    r["hero_name"] = json!("Beowulf");
    assert!(pick(&r).is_none());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn targets_do_not_travel_with_a_build() {
        let mut p = Plan {
            pinned: false, sync: None,
            slots: Default::default(),
            tiers: Default::default(),
            name: "Night".into(),
            active: true,
            favorite: true,
            goals: Goals {
                hero: "Pied Piper".into(),
                talents: vec!["Virtuoso".into()],
                items: vec![Goal {
                    id: "Damage_Attack".into(),
                    count: 2,
                }],
            },
        };
        let copy = Plan::import(p.export().unwrap()).unwrap();
        assert_eq!(copy.goals, p.goals);
        assert!(!copy.active && !copy.favorite);
        p.goals.items[0].count = 0;
        assert!(p.check().is_err());
        p.goals.items.clear();
        p.goals.hero = "Beowulf".into();
        assert!(p.check().is_err());
    }
}

pub(crate) struct MirrorTarget<'a> {
    pub name: &'a str,
    pub cost: u32,
    pub shards: u32,
    held: u64,
    wanted: u64,
}

// The route and the open menu budget for the same cheapest missing copy.
// Neither confirms which cards the Mirror actually offers.
pub(crate) fn mirror_target<'a>(row: &Row, goals: &'a Goals) -> Option<MirrorTarget<'a>> {
    if row.get("inventory_status")? != "reconciled"
        || row
            .get("review_inventory_unknown")
            .is_some_and(|v| v == true)
        || crate::coach::limited(row)
        || heroes::identify(row)?.name != goals.hero
        || items::prioritize_survival(row)
        || crate::modifiers::Modifiers::read(row).no_feathers
        || row
            .get("revives")
            .and_then(|v| v.as_u64())
            .is_some_and(|n| n <= 1)
    {
        return None;
    }
    let held = row.get("item_stacks")?.as_object()?;
    let shards = items::balance(row)?;
    goals
        .items
        .iter()
        .filter_map(|goal| {
            let count = held.get(&goal.id)?.as_u64()?;
            // A linked save can still include a traded card. Do not rank
            // disputed ownership or promote replay estimates to verified stacks.
            if count == 0
                || count >= goal.count
                || row
                    .get("review_stacks")
                    .is_some_and(|review| review.get(&goal.id) != held.get(&goal.id))
            {
                return None;
            }
            Some(MirrorTarget {
                name: items::name(&goal.id),
                cost: u32::from(items::mirror_cost(row, &goal.id)?),
                shards,
                held: count,
                wanted: goal.count,
            })
        })
        .min_by_key(|target| target.cost)
}

fn mirror_budget(row: &Row, goals: &Goals) -> Option<Advice> {
    if row.get("selection_kind")? != "mirror"
        || row.get("selection_screen")? != "MagicMirrorMenu"
        || row.get("selection_serial")?.as_u64()? == 0
        || row.get("selection_blocked").is_some_and(|v| v == true)
        || row.get("shop").is_some_and(|v| v == 1)
    {
        return None;
    }
    let MirrorTarget {
        name,
        cost,
        shards,
        held,
        wanted,
    } = mirror_target(row, goals)?;
    let budget = if cost > shards {
        format!("{} short", cost - shards)
    } else {
        format!("{} left", shards - cost)
    };
    Some(Advice {
        kind: AdviceKind::Info,
        pair: None,
        title: format!("Mirror target · {name}"),
        detail: format!("{held}/{wanted} · If offered ~{cost} shards · {budget}"),
    })
}

#[test]
fn mirror_rechecks_targets_and_discounts_after_each_purchase() {
    use serde_json::json;
    let mut row = json!({"selection_screen":"MagicMirrorMenu","selection_kind":"mirror","selection_serial":1,
        "hero_name":"Beowulf","hp":90,"max_hp":100,"inventory_status":"reconciled","shards":229,
        "item_stacks":{"Damage_Attack":1,"Reduce_All_DS_Price":1},
        "reduce_all_dream_shard_prices":0.9,"dream_shard_costs_modifier":1});
    let goals = Goals {
        hero: "Beowulf".into(),
        items: ["Damage_Attack", "Reduce_All_DS_Price"]
            .map(|id| Goal {
                id: id.into(),
                count: 2,
            })
            .to_vec(),
        ..Default::default()
    };
    let preview = |v: &serde_json::Value| mirror_budget(v.as_object().unwrap(), &goals);
    let first = preview(&row).unwrap();
    assert_eq!(first.title, "Mirror target · Dreamcatcher");
    assert_eq!(first.detail, "1/2 · If offered ~90 shards · 139 left");
    row["shards"] = json!(139);
    row["item_stacks"]["Reduce_All_DS_Price"] = json!(2);
    row["reduce_all_dream_shard_prices"] = json!(0.81);
    assert_eq!(
        preview(&row).unwrap().detail,
        "1/2 · If offered ~122 shards · 17 left"
    );
    row["selection_blocked"] = json!(true);
    assert!(preview(&row).is_none());
    row["selection_blocked"] = json!(false);
    row["selection_serial"] = json!(2);
    row["item_stacks"]["Damage_Attack"] = json!(2);
    assert!(preview(&row).is_none());
}

#[test]
fn mirror_budget_is_conditional_on_current_ownership_and_price() {
    use serde_json::json;
    let mut r=json!({"selection_screen":"MagicMirrorMenu","selection_kind":"mirror","selection_serial":1,
        "hero_name":"Beowulf","hp":90,"max_hp":100,"inventory_status":"reconciled","shards":100,
        "item_stacks":{"Damage_Attack":1},"reduce_all_dream_shard_prices":0.81,
        "reduce_sandman_dream_shard_prices":0.5,"dream_shard_costs_modifier":1});
    let goals=Goals{hero:"Beowulf".into(),items:vec![Goal{id:"Damage_Attack".into(),count:2}],..Default::default()};
    let preview=|v:&serde_json::Value| mirror_budget(v.as_object().unwrap(),&goals);
    assert_eq!(preview(&r).unwrap().detail,"1/2 · If offered ~122 shards · 22 short");
    r["shards"]=json!(123);
    assert!(preview(&r).unwrap().detail.ends_with("1 left"));
    for key in ["selection_screen","selection_serial","inventory_status","item_stacks","reduce_all_dream_shard_prices","shards"] {
        let mut missing=r.clone();
        missing.as_object_mut().unwrap().remove(key);
        assert!(preview(&missing).is_none());
    }
    for count in [0,2,3] {
        r["item_stacks"]["Damage_Attack"]=json!(count);
        assert!(preview(&r).is_none());
    }
    assert!(items::mirror_cost(r.as_object().unwrap(),"Defense_Heal").is_none());
}
