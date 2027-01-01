use super::*;
fn data() -> Value {
    serde_json::from_slice(include_bytes!("../../tests/catalog.json")).unwrap()
}
fn example(action: &str, scenario: Value) -> Value {
    run(action, &data(), &scenario).unwrap()
}
fn event(result: &Value, key: &str) -> Option<usize> {
    list(&result["events"]).position(|e| e["event"] == key)
}
#[test]
fn safe_rules_and_shared_inventory() {
    let v = data();
    let s = json!({"country":"US","age":10,"inventory":{"pass":1,"box":9}});
    let page = run("preview", &v, &s).unwrap();
    let rows = &page["listings"];
    assert_eq!(
        rows[1]["reasons"],
        json!(["country_blocked", "age_below_minimum", "already_owned"])
    );
    assert_eq!(rows[1]["items"][0]["id"], "pass");
    assert_eq!(rows[2]["available"], true);
    assert_eq!(
        rows[3]["reasons"],
        json!(["insufficient_capacity", "already_owned"])
    );
    assert_eq!(
        rows[3]["comparison"],
        json!({"difference":900,"standalone":1400})
    );
    assert_eq!(rows[3]["items"][0]["odds"], "A 75%, B 25%");
    assert_eq!(
        example("preview", json!({}))["listings"][1]["reasons"],
        json!(["country_required", "age_required"])
    );
    let mut v = data();
    v["entitlements"][0]["offerRestrictions"] = json!({"blockedPlatformFamilies":["Xbox"]});
    assert_eq!(
        run("preview", &v, &json!({"platform":"Xbox"})).unwrap()["listings"][0]["reasons"],
        json!(["platform_blocked"])
    );
    assert_eq!(
        run("preview", &v, &json!({"platform":"Windows"})).unwrap()["listings"][0]["available"],
        true
    );
}
#[test]
fn canceled_or_incomplete_receipts_never_grant() {
    for mode in ["cancel", "error", "missing_delta"] {
        let r = example(
            "simulate",
            json!({"offerId":"kit","outcome":mode,"inventory":{"box":5}}),
        );
        assert_eq!(r["before"], r["after"]);
        assert_eq!(r["granted"], 0);
        assert_eq!(r["buyOfferResult"], mode == "missing_delta");
        assert!(event(&r, "Success").is_none());
        assert_eq!(r["realTransactions"], false);
    }
    let dup = example("simulate", json!({"offerId":"kit","outcome":"duplicate"}));
    assert!(event(&dup, "ConcurrentPromptSuppressed").is_some());
    assert_eq!(dup["after"], json!({"pass":1,"box":2}));
    assert_eq!(dup["simulatedVBucks"], 500);
    let blocked = example("simulate", json!({"offerId":"kit","inventory":{"pass":1}}));
    assert_eq!(blocked["state"], "blocked");
    assert!(blocked["buyOfferResult"].is_null());
}
#[test]
fn consume_confirmation_requires_both_delta_and_response() {
    let mut v = data();
    v["entitlements"][1]["autoConsume"] = json!(true);
    v["entitlements"][0]["triggers"]["generateOwnershipConfirmedTriggerBinding"] = json!(true);
    for mode in ["delta_first", "success"] {
        let out = run(
            "simulate",
            &v,
            &json!({"offerId":"box","inventory":{"box":4},"outcome":mode}),
        )
        .unwrap();
        assert_eq!(out["after"], json!({"box":4}));
        let i = |key| event(&out, key).unwrap();
        assert_eq!(i("ConsumeTrue") < i("Decrease"), mode == "success");
        assert!(
            i("Consumed") > i("ConsumeTrue").max(i("Decrease")) && i("Success") > i("Consumed")
        );
        assert_eq!(out["consumed"], 1);
    }
    let failed = run(
        "simulate",
        &v,
        &json!({"offerId":"box","outcome":"consume_failed"}),
    )
    .unwrap();
    assert_eq!(failed["after"]["box"], 1);
    assert_eq!(failed["consumed"], 0);
    assert!(event(&failed, "Success").is_none());
    let removed = run(
        "simulate",
        &v,
        &json!({"offerId":"box","inventory":{"box":3},"outcome":"removed"}),
    )
    .unwrap();
    assert_eq!(removed["consumed"], 0);
    assert_eq!(removed["after"]["box"], 2);
    let restored = run(
        "simulate",
        &v,
        &json!({"offerId":"kit","inventory":{"pass":1},"outcome":"restore"}),
    )
    .unwrap();
    assert_eq!(restored["granted"], 0);
    assert!(event(&restored, "OwnershipConfirmed").is_some());
}
#[test]
fn dynamic_inputs_store_fallback_fill_and_empty() {
    let mut v = data();
    v["entitlements"][1]["dynamicOffer"] = json!({"priceBehavior":"runtime"});
    v["bundles"][0]["items"][1]["quantityBehavior"] = json!("runtime");
    v["bundles"][0]["items"][0]["quantityBehavior"] = json!("fill-to-max");
    let show = |s| run("preview", &v, &s).unwrap();
    let list = show(json!({"prices":{"box":250}}));
    assert_eq!(list["directOnly"], json!(["kit"]));
    assert_eq!(list["listings"][2]["price"], 500);
    let direct = show(json!({"delivery":"direct"}));
    let row = |page: &Value, k: &str| list_row(page, k);
    assert_eq!(
        row(&direct, "box")["reasons"],
        json!(["runtime_price_required"])
    );
    assert_eq!(
        row(&direct, "kit")["reasons"],
        json!(["runtime_quantity_required"])
    );
    let direct =
        show(json!({"delivery":"direct","prices":{"box":250},"quantities":{"kit":{"box":0}}}));
    assert_eq!(row(&direct, "box")["price"], 250);
    assert_eq!(row(&direct, "kit")["items"].as_array().unwrap().len(), 1);
    assert_eq!(row(&direct, "kit")["items"][0]["id"], "pass");
    let out=run("simulate",&v,&json!({"delivery":"direct","offerId":"kit","inventory":{"pass":1},"quantities":{"kit":{"box":0}}})).unwrap();
    assert_eq!(out["state"], "blocked");
    let mut v = data();
    v["bundles"][0]["items"] =
        json!([{"entitlementId":"box","quantity":1,"quantityBehavior":"fill-to-max"}]);
    assert_eq!(
        run(
            "simulate",
            &v,
            &json!({"offerId":"kit","delivery":"direct","inventory":{"box":7}})
        )
        .unwrap()["granted"],
        3
    );
    assert_eq!(
        run("matrix", &v, &json!({"offerId":"kit"})).unwrap()["failed"],
        0
    );
}
fn list_row(page: &Value, k: &str) -> Value {
    list(&page["listings"])
        .find(|r| r["id"] == k)
        .unwrap()
        .clone()
}
#[test]
fn matrix_is_deterministic_replayable_and_flags_unexercised_offers() {
    let mut v = data();
    v["entitlements"][1]["autoConsume"] = json!(true);
    let original = v.clone();
    let play = |a| run("matrix", &v, &a).unwrap();
    let cases = play(json!({"age":21,"country":"CA"}));
    assert_eq!(cases, play(json!({"age":21,"country":"CA"})));
    assert_eq!(cases["total"], 38);
    assert_eq!(cases["failed"], 0);
    assert_eq!(cases["passed"], 38);
    for case in list(&cases["cases"]) {
        let trace = run("simulate", &v, &case["scenario"]).unwrap();
        assert_eq!(trace["state"], case["state"]);
        assert_eq!(trace["granted"], case["granted"]);
    }
    let gated = play(json!({"country":"US","age":21,"offerId":"alt"}));
    assert_eq!(gated["blocked"], 6);
    assert_eq!(gated["passed"], 3);
    assert_eq!(gated["cases"][0]["passed"], false);
    assert_eq!(v, original);
}
#[test]
fn audit_finds_unlisted_alternates_overlaps_and_nested_costs() {
    let mut v = data();
    v["storefrontMembership"]["allOffers"] = json!([{"bundleId":"kit"}]);
    v["entitlements"][0]["alternateOffers"][0]
        .as_object_mut()
        .unwrap()
        .remove("restrictions");
    v["bundles"][0]["priceVBucks"] = json!(2000);
    let report = run("audit", &v, &json!({})).unwrap();
    assert_eq!(report["comparisons"][0]["difference"], -600);
    assert_eq!(report["coverage"]["storeReachable"], 3);
    assert_eq!(report["graph"]["edges"].as_array().unwrap().len(), 4);
    for rule in ["bundle_premium", "price_overlap"] {
        assert!(list(&report["issues"]).any(|i| i["code"] == rule), "{rule}");
    }
    v["storefrontMembership"]["allOffers"] = json!([]);
    assert!(list(&run("audit", &v, &json!({})).unwrap()["issues"])
        .any(|i| i["code"] == "code_only" && i["id"] == "alt"));
    v["bundles"][0]["items"] = json!([{"bundleId":"kit","quantity":1}]);
    assert!(run("preview", &v, &json!({"delivery":"direct"})).is_err());
}
#[test]
fn invalid_scenarios_do_not_silently_guess() {
    for a in [
        json!({"platform":"xbox"}),
        json!({"age":-1}),
        json!({"country":"xx"}),
        json!({"realPlayer":"x"}),
        json!({"inventory":{"pass":2}}),
        json!({"inventory":{"alt":1}}),
        json!({"prices":{"box":500}}),
        json!({"quantities":{"kit":{"box":1}}}),
        json!({"storefront":"other"}),
    ] {
        assert!(run("preview", &data(), &a).is_err());
    }
    assert!(call(&data(), &json!({"action":"preview","extra":1})).is_err());
    assert!(run(
        "simulate",
        &data(),
        &json!({"offerId":"pass","outcome":"wrong"})
    )
    .is_err());
    let mut v = data();
    v["storefrontMembership"]["allOffers"] = json!([]);
    assert!(run("simulate", &v, &json!({"offerId":"pass"})).is_err());
    v["entitlements"][1]["id"] = json!("pass");
    assert!(run("preview", &v, &json!({})).is_err());
}

#[test]
fn saved_checks_identify_user_visible_changes_without_changing_the_catalog() {
    let mut catalog = data();
    let original = catalog.clone();
    let record=call(&catalog,&json!({"action":"record","scenario":{"offerId":"pass","outcome":"cancel","delivery":"direct"}})).unwrap();
    assert_eq!(
        record["suite"]["checks"][0]["expected"]["simulatedVBucks"],
        0
    );
    let mut suite = record["suite"].clone();
    let second = example(
        "record",
        json!({"offerId":"box","delivery":"store","inventory":{"box":1}}),
    );
    suite["checks"]
        .as_array_mut()
        .unwrap()
        .push(second["suite"]["checks"][0].clone());
    assert_eq!(run("check", &catalog, &suite).unwrap()["matched"], 2);
    assert_eq!(run("check", &catalog, &record).unwrap()["ok"], true);
    assert_eq!(catalog, original);
    catalog["entitlements"][0]["description"] = json!("Copy only");
    assert_eq!(run("check", &catalog, &suite).unwrap()["ok"], true);
    catalog["entitlements"][0]["priceVBucks"] = json!(750);
    catalog["entitlements"][1]["autoConsume"] = json!(true);
    let actual = call(&catalog, &json!({"action":"check","suite":suite})).unwrap();
    assert_eq!(actual["ok"], false);
    assert_eq!(actual["changed"], 2);
    assert_eq!(
        actual["checks"][0]["differences"],
        json!([{"field":"price","expected":500,"actual":750}])
    );
    let diff = &actual["checks"][1]["differences"];
    for field in ["events", "items", "consumed", "inventory"] {
        assert!(list(diff).any(|x| x["field"] == field), "{field}: {diff}");
    }
    catalog["entitlements"][1]["maxCount"] = json!(0);
    let report = run("check", &catalog, &suite).unwrap();
    assert_eq!(report["unavailable"], 1);
    assert_eq!(report["checks"][1]["status"], "unavailable");
}

#[test]
fn saved_checks_detect_removed_routes_and_identity_changes() {
    let mut v = data();
    let record = example("record", json!({"offerId":"kit","delivery":"store"}));
    let snapshot = record.clone();
    v["bundles"][0]["verseKey"] = json!("shop_kit");
    let report = run("check", &v, &record).unwrap();
    assert_eq!(report["checks"][0]["differences"][0]["field"], "verseKey");
    v["storefrontMembership"]["allOffers"]
        .as_array_mut()
        .unwrap()
        .pop();
    let report = run("check", &v, &record).unwrap();
    assert_eq!(report["unavailable"], 1);
    assert_eq!(report["ok"], false);
    assert_eq!(report["checks"][0]["differences"], json!([]));
    assert_eq!(record, snapshot);
    assert_eq!(run("check", &data(), &record).unwrap()["matched"], 1);
}

#[test]
fn saved_checks_refuse_malformed_imports_duplicates_and_ambient_authority() {
    let suite = example("record", json!({"offerId":"box","outcome":"duplicate"}))["suite"].clone();
    for p in [
        "/checks/0/expected/price",
        "/checks/0/scenario/offerId",
        "/checks/0/expected/events/0/quantity",
        "/checks/0/expected/items/0/limit",
    ] {
        let mut invalid = suite.clone();
        *invalid.pointer_mut(p).unwrap() = json!({"file":"ignored"});
        assert!(run("check", &data(), &invalid).is_err());
    }
    for k in ["expected", "scenario"] {
        let mut invalid = suite.clone();
        invalid["checks"][0][k]["project"] = json!("untrusted");
        assert!(saved::validate(&invalid, false).is_err());
    }
    let mut invalid = suite.clone();
    invalid["checks"][0]["scenario"]["country"] = json!("ZZ");
    assert!(saved::validate(&invalid, false).is_err());
    let mut two = suite.clone();
    two["checks"]
        .as_array_mut()
        .unwrap()
        .push(suite["checks"][0].clone());
    assert!(run("check", &data(), &two).is_err());
    assert!(run("check", &data(), &saved::empty()).is_err());
    assert!(call(
        &data(),
        &json!({"action":"check","suite":suite,"path":"ignored"})
    )
    .is_err());
    assert!(call(
        &data(),
        &json!({"action":"check","suite":suite,"scenario":{}})
    )
    .is_err());
    assert!(call(&data(), &json!({"action":"simulate","suite":suite})).is_err());
    assert!(call(&data(), &json!({"action":"check","suite":suite})).is_ok());
}

#[test]
fn proposed_edits_distinguish_new_problems_from_existing_ones() {
    let catalog = data();
    let mut saved = example(
        "record",
        json!({"offerId":"pass","delivery":"direct","outcome":"cancel"}),
    )["suite"]
        .clone();
    let mut other = saved["checks"][0].clone();
    other["label"] = json!("Success at updated price");
    other["scenario"]["outcome"] = json!("success");
    other["expected"] =
        example("record", other["scenario"].clone())["suite"]["checks"][0]["expected"].clone();
    other["expected"]["price"] = json!(650);
    other["expected"]["simulatedVBucks"] = json!(650);
    saved["checks"].as_array_mut().unwrap().push(other);
    let op =
        json!([{"op":"update","group":"entitlements","id":"pass","value":{"priceVBucks":650}}]);
    let now = run("check", &catalog, &saved).unwrap();
    assert_eq!(now["matched"], 1);
    let projected = projected(&catalog, true, &saved, &op).unwrap();
    assert_eq!(projected["dryRun"], true);
    assert_eq!(projected["matched"], 1);
    assert_eq!(projected["changed"], 1);
    assert_eq!(projected["projection"]["newlyAffected"], 1);
    assert_eq!(projected["projection"]["resolved"], 1);
    let moves = &projected["projection"]["transitions"];
    assert_eq!(
        moves[0],
        json!({"index":0,"kind":"introduced","from":"matched","to":"changed",
        "fields":["price"],"values":[{"field":"price","expected":500,"current":500,"proposed":650}]})
    );
    assert_eq!(moves[1]["kind"], "resolved");
    assert_eq!(moves[1]["fields"], json!(["price", "simulatedVBucks"]));
    assert_eq!(
        moves[1]["values"][1],
        json!({"field":"simulatedVBucks","expected":650,"current":500,"proposed":650})
    );
    assert!(!moves.to_string().contains("Success at updated price"));
    assert_eq!(
        projected["checks"][0]["differences"],
        json!([{"field":"price","expected":500,"actual":650}])
    );
    assert_eq!(catalog, data());
    assert_eq!(run("check", &catalog, &saved).unwrap(), now);
    let mut wrong = now.clone();
    wrong["checks"][0]["offerId"] = json!("other");
    assert!(saved::transition(&now, &wrong).is_err());
    for bad in [
        json!([]),
        json!([{"op":"update","group":"entitlements","id":"pass","value":{"priceVBucks":17}}]),
        json!({"path":"not_a_file"}),
    ] {
        assert!(call(
            &catalog,
            &json!({"action":"check","suite":saved,"operations":bad})
        )
        .is_err());
    }
}

#[test]
fn impact_keeps_existing_and_revised_results_separate() {
    let catalog = data();
    let mut suite = example(
        "record",
        json!({"offerId":"pass","outcome":"success","delivery":"direct"}),
    )["suite"]
        .clone();
    suite["checks"][0]["expected"]["price"] = json!(750);
    suite["checks"][0]["expected"]["granted"] = json!(2);
    let mut missing = suite["checks"][0].clone();
    missing["scenario"]["offerId"] = json!("retired_example");
    suite["checks"].as_array_mut().unwrap().push(missing);
    let checks = run("check", &catalog, &suite).unwrap();
    let same = saved::transition(&checks, &checks).unwrap();
    assert_eq!(same["newlyAffected"], 0);
    assert_eq!(same["resolved"], 0);
    assert_eq!(same["transitions"][0]["kind"], "existing");
    assert_eq!(same["transitions"][1]["kind"], "existing");
    assert_eq!(same["transitions"][1]["to"], "unavailable");
    let next = projected(
        &catalog,
        true,
        &suite,
        &json!([{"op":"update","group":"entitlements","id":"pass","value":{"priceVBucks":650}}]),
    )
    .unwrap();
    let p = &next["projection"];
    assert_eq!(p["newlyAffected"], 0);
    assert_eq!(p["resolved"], 0);
    let moved = &p["transitions"][0];
    assert_eq!(moved["kind"], "revised");
    assert_eq!(moved["fields"], json!(["price", "simulatedVBucks"]));
    assert_eq!(
        moved["values"][0],
        json!({"field":"price","expected":750,"current":500,"proposed":650})
    );
    assert_eq!(p["transitions"][1]["kind"], "existing");
    let mut wrong = next.clone();
    wrong["checks"][0]["differences"][0]["expected"] = json!(900);
    assert!(saved::transition(&checks, &wrong).is_err());
    let matching = run(
        "check",
        &catalog,
        &example("record", json!({"offerId":"pass"}))["suite"],
    )
    .unwrap();
    let hidden = saved::transition(&matching, &matching).unwrap();
    assert_eq!(hidden["transitions"], json!([]));
}

#[test]
fn selected_matrix_cells_generate_a_portable_suite() {
    let player = json!({"country":"CA","age":18,"platform":"Windows"});
    let request = json!({"scenario":player,"cases":[{"offerId":"pass","case":"cancel"},{"offerId":"pass","case":"capacity"},{"offerId":"box","case":"success"}]});
    let result = example("record_matrix", request.clone());
    assert_eq!(result["recorded"], 3);
    let checks = &result["suite"]["checks"];
    assert_eq!(checks[0]["scenario"]["outcome"], "cancel");
    assert_eq!(checks[0]["expected"]["simulatedVBucks"], 0);
    assert_eq!(checks[1]["scenario"]["inventory"]["pass"], 1);
    assert_eq!(checks[1]["expected"]["state"], "blocked");
    assert!(text(&checks[1]["label"]).ends_with("Inventory at capacity"));
    assert_eq!(example("check", result.clone())["matched"], 3);
    let mut call_args = request.clone();
    call_args["action"] = json!("record_matrix");
    assert_eq!(call(&data(), &call_args).unwrap(), result);
    assert_eq!(result["projectWrites"], false);
    assert_eq!(result["realTransactions"], false);
    let matrix = example("matrix", player);
    for (member, cell) in list(&checks).zip(list(&request["cases"])) {
        let row = list(&matrix["cases"])
            .find(|r| r["offerId"] == cell["offerId"] && r["case"] == cell["case"])
            .unwrap();
        assert_eq!(member["scenario"], row["scenario"]);
    }
    let mut edited = data();
    edited["entitlements"][1]["priceVBucks"] = json!(450);
    let compared = run("check", &edited, &result).unwrap();
    assert_eq!(compared["changed"], 1);
    assert_eq!(compared["checks"][2]["status"], "changed");
}

#[test]
fn a_bad_matrix_selection_never_returns_partial_expectations() {
    let v = data();
    let good = json!({"offerId":"pass","case":"success"});
    let base = json!({"action":"record_matrix","scenario":{"age":18},"cases":[good]});
    assert!(call(&v, &base).is_ok());
    for bad in [
        good.clone(),
        json!({"offerId":"gone","case":"success"}),
        json!({"offerId":"pass","case":"invented"}),
        json!({"offerId":"pass","case":"consume_failed"}),
        json!({"offerId":"box","case":"cancel","expected":{}}),
        json!({"case":"cancel","offerId":7}),
    ] {
        let mut args = base.clone();
        args["cases"] = json!([good, bad]);
        assert!(call(&v, &args).is_err(), "{args}");
    }
    for bad in [
        json!({"inventory":{"pass":1}}),
        json!({"outcome":"error"}),
        json!({"storefront":""}),
        json!({"delivery":"store"}),
        json!({"age":-1}),
        json!({"offerId":"box"}),
    ] {
        let mut args = base.clone();
        args["scenario"] = bad;
        assert!(call(&v, &args).is_err(), "{args}");
    }
    for bad in [json!([]), Value::Null, Value::Array(vec![good.clone(); 65])] {
        let mut args = base.clone();
        args["cases"] = bad;
        assert!(call(&v, &args).is_err());
    }
    for key in ["operations", "suite", "label", "expected"] {
        let mut args = base.clone();
        args[key] = json!({});
        assert!(call(&v, &args).is_err());
    }
    let mut single = base;
    single["action"] = json!("record");
    assert!(call(&v, &single).is_err());
}
