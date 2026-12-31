//! Only a public Build Maker ID crosses the network boundary.
use super::{Goal, Plan};
use crate::{heroes, inventory};
use serde::Deserialize;
use std::time::Duration;

pub const LINK: &str = "https://buildmaker.ravenswatch.com/build/";
const LIMIT: usize = 512 * 1024;
type Result<T> = std::result::Result<T, String>;

pub fn id(link: &str) -> Result<&str> {
    let id = link
        .trim()
        .split(['?', '#'])
        .next()
        .and_then(|s| s.strip_prefix(LINK))
        .map(|s| s.strip_suffix('/').unwrap_or(s))
        .filter(|s| s.len() == 24 && s.bytes().all(|b| b.is_ascii_hexdigit()));
    id.ok_or_else(|| "Paste a public https://buildmaker.ravenswatch.com/build/… link.".into())
}

pub fn fetch(link: &str) -> Result<Plan> {
    let key = id(link)?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Could not start import")?;
    rt.block_on(async {
        // Use the same TLS provider as Buddy networking, including on cross builds.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|_| "Cannot start a secure connection")?;
        let mut response = client
            .get(format!(
                "https://buildmaker.ravenswatch.com/backend/builds/{key}"
            ))
            .send()
            .await
            .map_err(|_| "Cannot reach Build Maker. Check your connection and retry.")?;
        if !response.status().is_success() {
            return Err(format!(
                "Build Maker returned {}. Check that the build is public.",
                response.status()
            ));
        }
        let mut data = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| "Build download interrupted. Retry.")?
        {
            if chunk.len() > LIMIT - data.len() {
                return Err("Build Maker response too large".into());
            }
            data.extend_from_slice(&chunk);
        }
        parse(&data, key)
    })
}

#[derive(Deserialize)]
struct Response {
    build: Published,
}
#[derive(Deserialize)]
struct Published {
    #[serde(rename = "_id")]
    id: String,
    hero: String,
    title: String,
    talents: Vec<Option<Talent>>,
    items: Vec<Option<Object>>,
}
#[derive(Deserialize)]
struct Talent {
    id: String,
    #[serde(default)]
    rarity: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
}
#[derive(Deserialize)]
struct Object {
    id: String,
    quantity: u64,
}

fn guid(s: &str) -> Result<String> {
    let guid = uuid::Uuid::parse_str(s).map_err(|_| "Invalid game asset ID")?;
    Ok(uuid::Uuid::from_bytes(guid.to_bytes_le())
        .simple()
        .to_string())
}

fn parse(data: &[u8], key: &str) -> Result<Plan> {
    let b = serde_json::from_slice::<Response>(data)
        .map_err(|_| "Unreadable Build Maker response")?
        .build;
    if b.id != key || b.talents.len() > 64 || b.items.len() > 128 {
        return Err("Unexpected Build Maker data".into());
    }
    let hero = heroes::plan_catalog()
        .map(|(h, _)| h)
        .find(|h| {
            let slug = h.to_ascii_lowercase().replace(' ', "_");
            slug == b.hero || (slug == "pied_piper" && b.hero == "the_pied_piper")
        })
        .ok_or("Unsupported Build Maker hero")?;
    let row = [("hero_name".into(), hero.into())].into_iter().collect();
    let hero = heroes::identify(&row).ok_or("Unknown hero")?;
    let mut plan = Plan {
        name: b.title.trim().into(),
        ..Default::default()
    };
    plan.goals.hero = hero.name.clone();
    for t in b.talents.into_iter().flatten() {
        let name = inventory::SKILLS
            .get(&guid(&t.id)?)
            .and_then(|s| hero.talent_name(s))
            .ok_or("Unrecognized talent for this hero. Check the game version.")?;
        plan.goals.talents.push(name.into());
        let tier = match (t.kind.as_deref(), t.rarity.as_deref()) {
            (Some("ultimate"), _) => "Ultimate",
            (_, Some("legendary")) => "Legendary",
            (_, Some("epic")) => "Epic",
            (_, Some("rare")) => "Rare",
            (_, Some("common")) => "Common",
            _ => continue,
        };
        plan.tiers.insert(name.into(), tier.into());
    }
    for obj in b.items.into_iter().flatten() {
        let item = inventory::CATALOG
            .get(&guid(&obj.id)?)
            .ok_or("Unrecognized magical object. Check the game version.")?;
        plan.goals.items.push(Goal {
            id: item.id.clone(),
            count: obj.quantity,
        });
    }
    plan.check().map_err(|e| e.to_string())?;
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_public_links() {
        let key = "0123456789abcdef01234567";
        let url = format!("{LINK}{key}");
        assert_eq!(id(&format!(" {url}/?lang=en#here ")).unwrap(), key);
        for bad in [
            url.replace(".com/", ".com.evil/"),
            url.replace("https:", "http:"),
            format!("{url}/other"),
            format!("{LINK}../{key}"),
            format!("{LINK}abc"),
        ] {
            assert!(id(&bad).is_err());
        }
    }
    #[test]
    fn local_ids_and_counts() {
        let mut data = serde_json::json!({"build":{"_id":"example","hero":"the_pied_piper","title":"Test","talents":[null,{"id":"57a52939-9c9f-4300-a836-27f2ceb28b75","rarity":"legendary","name":"wrong"}],"items":[{"id":"9cca82a3-37c8-4aef-867b-aa03b3a1e325","quantity":5}]}});
        let read = |data: &serde_json::Value| parse(&serde_json::to_vec(data).unwrap(), "example");
        let p = read(&data).unwrap();
        assert_eq!(p.tiers["Virtuoso"], "Legendary");
        assert_eq!(p.goals.items[0].id, "Reduce_All_DS_Price");
        assert_eq!(p.goals.items[0].count, 5);
        assert!(!p.active);
        data["build"]["items"][0]["quantity"] = 0.into();
        assert!(read(&data).is_err());
        data["build"]["items"][0]["quantity"] = 1.into();
        data["build"]["talents"][1]["id"] = "bad".into();
        assert!(read(&data).is_err());
    }
    #[test]
    #[ignore = "requires a public Build Maker link"]
    fn public_link() {
        let p = fetch(&std::env::var("BUILD_MAKER_URL").unwrap()).unwrap();
        assert_eq!(Plan::import(p.export().unwrap()).unwrap().goals, p.goals);
    }
}
