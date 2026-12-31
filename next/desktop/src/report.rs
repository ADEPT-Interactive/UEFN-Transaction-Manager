use utm::{edit, Value};
pub fn describe(issues: &Value) -> String {
    edit::list(issues)
        .enumerate()
        .map(|(i, issue)| {
            let id = issue["id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("Catalog");
            let field = edit::text(&issue["field"]);
            let rule = match edit::text(&issue["rule"]) {
                "price_bounds_and_step" => "Use 50 to 5,000 V-Bucks in steps of 50.".into(),
                "required_unique" => "Supply a unique record ID.".into(),
                "invalid_duplicate_or_retired" => {
                    "Check for invalid, duplicate or retired Verse keys.".into()
                }
                "required_or_too_long" => "Enter text within the field limit.".into(),
                "country_code" => "Use a supported two-letter country code.".into(),
                "platform_family" => "Choose a supported platform family.".into(),
                "paid_random_odds_required" => {
                    "Add an odds disclosure for this paid random item.".into()
                }
                "random_item_odds_unused" => {
                    "Odds are present but the paid random item flag is off.".into()
                }
                "restriction_duplicate" => {
                    "Remove duplicate entries from the restriction list.".into()
                }
                "texture_expression" => "Use a texture reference such as Icons.Crate.".into(),
                other => other.replace('_', " "),
            };
            format!("{}. {id}  ·  {field}\n   {rule}", i + 1)
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn summary(report: &Value) -> String {
    ["issues", "warnings"]
        .iter()
        .filter_map(|key| {
            let rows = &report[*key];
            let count = edit::list(rows).count();
            if count == 0 {
                return None;
            }
            let heading = if *key == "issues" {
                "Errors"
            } else {
                "Warnings"
            };
            Some(format!("{heading} ({count})\n{}", describe(rows)))
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}
#[cfg(test)]
mod tests {
    use super::*;
    use utm::json;
    #[test]
    fn report_keeps_all_issues() {
        let output = describe(&json!([
            {"id":"bundle","field":"priceVBucks","rule":"price_bounds_and_step"},
            {"field":"allOffers","rule":"invalid_membership"}
        ]));
        assert!(output.contains("1. bundle  ·  priceVBucks"));
        assert!(output.contains("2. Catalog  ·  allOffers"));
        assert!(output.contains("invalid membership"));
    }

    #[test]
    fn warnings_visible_on_valid_catalog() {
        let v = json!({"valid":true,"issues":[],"warnings":[{"id":"x","field":"flags","rule":"paid_random_odds_required"}]});
        assert!(summary(&v).contains("odds disclosure"));
    }
}
