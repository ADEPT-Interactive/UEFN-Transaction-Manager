//! Shared editing primitives. The renderer never picks public stems or writes project files.
use utm_desktop::{model::Draft, utm::{catalog::Result, edit::{list, text}, json, Value}};
use std::collections::HashSet;

use utm_desktop::utm::identity::{allocate,identities};

fn rekey(row: &mut Value, used: &mut HashSet<String>, name: &str) -> Result<()> {
    let id = allocate(used, name);
    row["id"] = json!(id);
    row["name"] = json!(name);
    row["verseKey"] = json!(id);
    row.as_object_mut().ok_or("Invalid catalog row")?.remove("publicIdentity");
    if let Some(children) = row.get_mut("alternateOffers").and_then(Value::as_array_mut) {
        for child in children {
            let copy = format!("{} copy", text(&child["name"]).chars().take(45).collect::<String>());
            rekey(child, used, &copy)?;
        }
    }
    Ok(())
}

pub fn create(d: &mut Draft, args: &Value) -> Result<()> {
    let kind = text(&args["kind"]);
    if kind=="template" {
        let (mut ops,_)=utm_desktop::utm::templates::create(&d.data,&args["templateRequest"])?;
        let id = ops[0]["value"]["id"].as_str().ok_or("Missing template ID")?.to_owned();
        if args["listed"]==true {
            let mut entries=d.data["storefrontMembership"]["allOffers"].clone();
            entries.as_array_mut().ok_or("Missing All Offers")?.push(json!({"entitlementId":id}));
            ops.as_array_mut().unwrap().push(json!({"op":"set","group":"allOffers","value":entries}));
        }
        d.transact(ops)?;
        d.selection=id;
        return Ok(())
    }
    let name = text(&args["name"]).trim();
    if name.is_empty() || name.chars().count()>50 {return Err("Use a name between 1 and 50 characters.".into());}
    let mut used = identities(&d.data);
    let (group,parent,mut row) = match kind {
        "duplicate" => {
            let op = d.target()?;
            (text(&op["group"]).to_owned(),op["parentId"].clone(),d.selected().ok_or("Select an offer")?.0.clone())
        }
        "focused" => ("focused".to_owned(),Value::Null,json!({"entries":[],"generateTriggerBinding":false})),
        _ => {
            // Use the same defaults and structural checks as the other native hosts.
            let mut temp = d.clone();
            temp.add(kind)?;
            let op = temp.target()?;
            let mut row = temp.selected().ok_or("Missing new offer")?.0.clone();
            row["shortDescription"] = json!(name);
            row["description"] = json!(name);
            row["priceVBucks"] = args["price"].clone();
            (text(&op["group"]).to_owned(),op["parentId"].clone(),row)
        }
    };
    rekey(&mut row,&mut used,name)?;
    if kind!="duplicate" && kind!="focused" {
        let asset = text(&d.data["generatedModuleConfiguration"]["assetFolderName"]);
        let expr = text(&args["icon"]).trim();
        row["iconTexture"] = if !expr.is_empty(){ json!(expr) }
            else {json!(format!("{asset}.{}",text(&row["verseKey"])))};
    }
    let id = text(&row["id"]).to_owned();
    let mut ops = json!([{"op":"create","group":group,"parentId":parent,"value":row}]);
    if kind != "focused" && args["listed"]==true {
        let mut entries=d.data["storefrontMembership"]["allOffers"].clone();
        let item=match group.as_str(){
            "bundles"=>json!({"bundleId":id}),
            "alternateOffers"=>json!({"entitlementId":parent,"offerVerseKey":row["verseKey"]}),
            _=>json!({"entitlementId":id})
        };
        entries.as_array_mut().ok_or("Missing All Offers")?.push(item);
        ops.as_array_mut().unwrap().push(json!({"op":"set","group":"allOffers","value":entries}));
    }
    d.transact(ops)?;
    d.selection = id;
    Ok(())
}

/// A complete listing edit (details, bundle and storefront membership) has one undo step.
pub fn apply(d: &mut Draft, value: &Value) -> Result<()> {
    let mut op=d.target()?;
    let fields=&value["fields"];
    let flags=&fields["flags"];
    if flags["paidRandomItem"]==true && text(&flags["paidRandomItemOdds"]).trim().is_empty() {
        return Err("Include the actual odds before enabling paid random items.".into());
    }
    op["value"]=fields.clone();
    let mut ops=vec![op];
    let row=d.selected().ok_or("Select an offer")?.0;
    let mut next=row.clone();
    for (key,v) in fields.as_object().ok_or("Missing edited fields")?{next[key]=v.clone()}
    let restricted=row.get("items").is_some()&&utm_desktop::utm::preset::dynamic_bundle(&next);
    let direct=value["directOnly"]==true;
    if direct&&!restricted{return Err("Only runtime bundles use this conversion.".into())}
    if direct {
        for g in list(&d.data["storefrontMembership"]["focused"]){
            let entries=list(&g["entries"]).filter(|r|r["bundleId"]!=row["id"]).collect::<Vec<_>>();
            if entries.len()!=list(&g["entries"]).count(){
                ops.push(json!({"op":"update","group":"focused","id":g["id"],"value":{"entries":entries}}))
            }
        }
    }
    if let Some(listed) = value["listed"].as_bool().map(|flag|flag&&!direct) {
        let reference=d.reference()?;
        let mut entries=d.data["storefrontMembership"]["allOffers"].clone();
        let a=entries.as_array_mut().ok_or("Missing All Offers")?;
        let same=|entry:&Value|entry["bundleId"]==reference["bundleId"]&&entry["entitlementId"]==reference["entitlementId"]
            && text(&entry["offerVerseKey"]).eq_ignore_ascii_case(text(&reference["offerVerseKey"]));
        if listed && !a.iter().any(same) {a.push(reference);}
        else if !listed {a.retain(|entry|!same(entry));}
        if d.data["storefrontMembership"]["allOffers"]!=entries {
            ops.push(json!({"op":"set","group":"allOffers","value":entries}));
        }
    }
    d.inspect_edit(Value::Array(ops))
}

pub fn store(d: &mut Draft, args: &Value) -> Result<()> {
    let id = text(&args["id"]);
    let entries=&args["entries"];
    let op=if id.is_empty() {
        json!({"op":"set","group":"allOffers","value":entries})
    } else if args["delete"]==true {
        json!({"op":"delete","group":"focused","id":id})
    } else {
        let group=list(&d.data["storefrontMembership"]["focused"]).find(|g|g["id"]==id).ok_or("This storefront is no longer available.")?;
        let mut fields=json!({});
        if group["name"]!=args["name"]{fields["name"]=args["name"].clone()}
        if (group["generateTriggerBinding"]==true)!=(args["binding"]==true){fields["generateTriggerBinding"]=args["binding"].clone()}
        if group["entries"]!=*entries{fields["entries"]=entries.clone()}
        json!({"op":"update","group":"focused","id":id,"value":fields})
    };
    d.inspect_edit(json!([op]))
}

/// This is a real, exportable offline catalog. It has no linked project and no imported assets.
pub fn example() -> Draft {
    let mut d = Draft::empty("Summit Isles".into());
    let mut entries=vec![];
    let mut offers=vec![];
    for (key,name,price,limit,short,description) in [
        ("expedition_pass","Expedition Pass",750,1,"Unlock the alpine trails.","Access the observatory, the summit lift and every marked trail on the island."),
        ("prism_shards","Prism Shards",250,50,"Refill your crafting pouch.","A pack of bright mineral shards for the crafting station in Base Camp."),
        ("trail_crate","Trail Supply Crate",500,10,"Stock up for the climb.","One climbing rope, two torches and a return ticket to Base Camp."),
        ("summit_badge","Summit Badge",300,1,"A marker of the high peaks.","Show the summit insignia beside your name in the lodge."),
        ("lift_ticket","Lift Ticket",100,20,"Ride the lift once.","Redeem at Base Camp for a single ride to the northern ridge."),
        ("north_compass","Northstar Compass",400,1,"Discover concealed trails.","Reveal three hidden trails on your expedition map."),
        ("lantern","Aurora Lantern",600,1,"Light the path ahead.","Equip an aurora lantern at the lodge for evening expeditions.")
    ] {
        let flag = key=="expedition_pass";
        offers.push(json!({"id":key,"verseKey":key,"name":name,"priceVBucks":price,
            "shortDescription":short,"description":description,"iconTexture":format!("EntitlementIcons.{key}"),
            "itemType":if limit==1{"durable"}else{"consumable"},"maxCount":limit,"autoConsume":false,
            "flags":{"paidArea":flag,"paidRandomItem":false,"consequentialToGameplay":flag,"paidRandomItemOdds":""},
            "triggers":{"generateButtonBinding":flag,"generateTriggerBinding":true,"generateSuccessTriggerBinding":flag},
            "alternateOffers":[]}));
        entries.push(json!({"entitlementId":key}));
    }
    offers[0]["alternateOffers"]=json!([{"id":"weekend","verseKey":"weekend_pass","name":"Weekend Pass","priceVBucks":550,"shortDescription":"Weekend access offer","description":"An alternate offer for the Expedition Pass.","iconTexture":"EntitlementIcons.expedition_pass"}]);
    offers[1]["dynamicOffer"]=json!({"priceBehavior":"runtime"});
    d.data["entitlements"]=json!(offers);
    d.data["bundles"]=json!([{"id":"base_camp","verseKey":"base_camp","name":"Base Camp Bundle","priceVBucks":850,"shortDescription":"Set out with the essentials.","description":"Includes the Northstar Compass and a Trail Supply Crate.","iconTexture":"EntitlementIcons.base_camp","items":[{"entitlementId":"north_compass","quantity":1},{"entitlementId":"trail_crate","quantity":1}]}]);
    entries.push(json!({"bundleId":"base_camp"}));
    d.data["storefrontMembership"]=json!({"allOffers":entries,"focused":[{"id":"lodge","verseKey":"lodge","name":"Mountain Lodge","entries":[{"entitlementId":"expedition_pass","offerVerseKey":"weekend_pass"},{"entitlementId":"summit_badge"},{"bundleId":"base_camp"}],"generateTriggerBinding":true}]});
    d.selection="expedition_pass".into();
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn example_uses_production_generator()->Result<()>{
        let d=example();
        let report=utm_desktop::utm::edit::validate(&d.data);
        assert_eq!(report["valid"],true,"{report}");
        assert!(d.preview()?.contains("managed_transactions_device"));
        Ok(())
    }
    #[test]
    fn template_and_membership_are_atomic_and_undoable()->Result<()>{
        let mut d=Draft::sample();
        let initial=d.data.clone();
        let mut args=json!({"kind":"template","listed":true,"templateRequest":{"template":"random","name":"Signal Box"}});
        assert!(create(&mut d,&args).is_err());
        assert_eq!(d.data,initial);
        args["templateRequest"]["paidRandomItemOdds"]=json!("Gold 30%, silver 70%.");
        create(&mut d,&args)?;
        let row=d.selected().unwrap().0;
        assert_eq!(row["flags"]["paidRandomItem"],true);
        assert_eq!(row["verseKey"],"signal_box");
        assert!(list(&d.data["storefrontMembership"]["allOffers"]).any(|e|e["entitlementId"]==row["id"]));
        assert!(d.preview()?.contains("Gold 30%"));
        d.revert()?;
        assert_eq!(initial,d.data);
        Ok(())
    }
    #[test]
    fn copying_replaces_published_identities_and_reserves_retired_names()->Result<()>{
        let mut d=Draft::sample();
        d.selection="pass".into();
        d.data["retiredVerseKeys"]=json!(["pass_clone"]);
        let original=d.data.clone();
        create(&mut d,&json!({"kind":"duplicate","name":"Pass clone","listed":true}))?;
        let copy=d.selected().unwrap().0;
        assert_eq!(copy["verseKey"],"pass_clone_2");
        assert!(copy.get("publicIdentity").is_none());
        assert_ne!(copy["alternateOffers"][0]["verseKey"],"pass_alt");
        d.preview()?;
        d.revert()?;
        assert_eq!(d.data,original);
        Ok(())
    }
    #[test]
    fn rejected_listings_are_atomic_and_identity_is_immutable()->Result<()>{
        let mut d=example();
        let before=d.data.clone();
        for field in [json!({"priceVBucks":72}),json!({"verseKey":"x"}),json!({"flags":{"paidRandomItem":true}})]{
            assert!(apply(&mut d,&json!({"fields":field,"listed":false})).is_err());
            assert_eq!(before,d.data);
        }
        apply(&mut d,&json!({"fields":{"name":"Renamed"},"listed":false}))?;
        assert!(!list(&d.data["storefrontMembership"]["allOffers"]).any(|x|x==&d.reference().unwrap()));
        assert_eq!(d.revision,1);
        d.revert()?;
        assert_eq!(d.data,before);
        Ok(())
    }

    #[test]
    fn listing_to_runtime_conversion_reviews_affected_stores_and_reverts_once()->Result<()>{
        let mut d=Draft::sample();
        d.selection="kit".into();
        d.data["storefrontMembership"]["focused"]=json!([{"name":"Camp","id":"camp","verseKey":"camp","entries":[{"bundleId":"kit"},{"entitlementId":"box"}]}]);
        let before=d.data.clone();
        let mut args=json!({"fields":{"dynamicOffer":{"priceBehavior":"runtime"}},"listed":true});
        assert!(apply(&mut d,&args).is_err());
        assert_eq!(d.data,before);
        args["directOnly"]=json!(true);
        apply(&mut d,&args)?;
        assert_eq!(d.revision,1);
        assert_eq!(d.data["storefrontMembership"]["focused"][0]["entries"],json!([{"entitlementId":"box"}]));
        assert!(!list(&d.data["storefrontMembership"]["allOffers"]).any(|r|r["bundleId"]=="kit"));
        d.preview()?;
        d.revert()?;
        assert_eq!(d.data,before);
        Ok(())
    }
    #[test]
    fn inspector_repair_requires_actual_progress_and_allows_undo()->Result<()> {
        let mut d=Draft::sample();
        d.selection="pass".into();
        d.data["entitlements"][0]["priceVBucks"]=json!(73);
        d.data["entitlements"][1]["iconTexture"]=json!("?");
        let original=d.data.clone();
        assert!(apply(&mut d,&json!({"fields":{"name":"Change","priceVBucks":100},"listed":true})).is_err());
        apply(&mut d,&json!({"fields":{"priceVBucks":100},"listed":true}))?;
        assert!(d.preview().is_err());
        d.selection="box".into();
        apply(&mut d,&json!({"fields":{"iconTexture":"Icons.Box"},"listed":true}))?;
        d.preview()?;
        assert!(d.revert()? && d.revert()?);
        assert_eq!(d.data,original);
        Ok(())
    }
}
