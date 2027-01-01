//! Published Verse names follow the generator and the protected symbol set in 4.6.1.
use crate::{
    edit::{self, ident, list, text},
    Value,
};
const RESERVED: &[&str] = &[
    "alloffersstoretitle",
    "awaittransactioncallback",
    "basicentitlement",
    "cancelallsubscriptions",
    "consequentialtogameplay",
    "consumable",
    "description",
    "devicesubscriptions",
    "enabledebuglogging",
    "entitlementchangesubscriptions",
    "entitlementtype",
    "executepurchase",
    "executestorefront",
    "icon",
    "logdebug",
    "logerror",
    "logwarning",
    "marketplaceuiflight",
    "maxcount",
    "name",
    "offers",
    "onbegin",
    "onend",
    "onplayeradded",
    "onplayerremoved",
    "openalloffersstore",
    "paidarea",
    "paidrandomitem",
    "paidrandomitemodds",
    "playerjoinsubscription",
    "playerleftsubscription",
    "price",
    "releasemarketplaceui",
    "shortdescription",
    "showalloffers",
    "subscribetoplayer",
    "subscribetransactionevent",
    "tracksubscription",
    "transactioncallbacksended",
    "transactioncallbacksendsignal",
    "tryacquiremarketplaceui",
    "uemlogchannel",
    "uemlogger",
    "unsubscribefromplayer",
];
pub fn api(key: &str) -> String {
    let mut s = String::new();
    for w in key.split('_').filter(|w| !w.is_empty()) {
        let mut chars = w.chars();
        if let Some(c) = chars.next() {
            s.push(c.to_ascii_uppercase());
        }
        s.push_str(chars.as_str());
    }
    if s.is_empty() || s.as_bytes()[0].is_ascii_digit() {
        s.insert_str(0, "Item")
    }
    s
}
pub fn safe(value: &str) -> bool {
    ident(value)
        && RESERVED
            .binary_search(&value.to_ascii_lowercase().as_str())
            .is_err()
}
pub fn key_allowed(value: &str) -> bool {
    ident(value) && safe(&api(value))
}
/// Older manifests may inherit individual stems. Explicit adoption requires all of them.
pub fn valid_overrides(v: &Value, kind: &str) -> bool {
    overrides(v, kind, true)
}
pub fn valid_stored(v: &Value, kind: &str) -> bool {
    overrides(v, kind, false)
}
fn overrides(v: &Value, kind: &str, complete: bool) -> bool {
    let keys: &[&str] = match kind {
        "storefront" => &["apiStem"],
        "alternate_offer" => &["apiStem", "metadataStem", "priceStem", "offerStem"],
        "entitlement" | "bundle" => &[
            "apiStem",
            "metadataStem",
            "priceStem",
            "offerStem",
            "entitlementStem",
        ],
        _ => return false,
    };
    v.as_object().is_some_and(|obj| {
        (!complete || obj.len() == keys.len())
            && obj.iter().all(|(k, value)| {
                if !keys.contains(&k.as_str()) {
                    return false;
                }
                let name = text(value);
                safe(name) && safe(&api(name))
            })
    })
}
use std::collections::HashSet;

/// Include retired keys and storefronts when allocating a new local row.
pub fn identities(data: &Value) -> HashSet<String> {
    let mut used: HashSet<_> = edit::rows(data)
        .into_iter()
        .map(|(r, _)| r)
        .chain(list(&data["storefrontMembership"]["focused"]))
        .flat_map(|r| [text(&r["id"]), text(&r["verseKey"])])
        .map(str::to_ascii_lowercase)
        .collect();
    used.extend(list(&data["retiredVerseKeys"]).map(|x| text(x).to_ascii_lowercase()));
    used
}
pub fn allocate(used: &mut HashSet<String>, name: &str) -> String {
    let seed = name
        .split(|x: char| !x.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_")
        .to_ascii_lowercase();
    let mut seed: String = seed.chars().take(48).collect();
    if seed.is_empty() {
        seed = "offer".into();
    }
    if !edit::ident(&seed) {
        seed = format!("item_{seed}");
    }
    for n in 1.. {
        let id = if n == 1 {
            seed.clone()
        } else {
            format!("{seed}_{n}")
        };
        if key_allowed(&id) && used.insert(id.clone()) {
            return id;
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reserved_names_and_safe_conversion() {
        assert!(valid_stored(
            &crate::json!({"apiStem":"Pass"}),
            "entitlement"
        ));
        assert!(!key_allowed("on_begin"));
        assert!(!key_allowed("pRice"));
        assert!(key_allowed("price_2"));
        assert_eq!(api("_1_coin"), "Item1Coin");
        assert!(!key_allowed("étoile"));
        assert!(!valid_overrides(
            &crate::json!({"apiStem":"Pass"}),
            "entitlement"
        ));
        assert!(valid_overrides(
            &crate::json!({"apiStem":"Pass"}),
            "storefront"
        ));
    }
}
